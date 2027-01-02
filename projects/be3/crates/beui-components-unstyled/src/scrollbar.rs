use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use beui_view::primitives::*;
use beui_view::reactive::Draw;
use beui_view::reactive::NodeId;
use beui_view::reactive::Painter;
use beui_view::reactive::*;
use beui_view::types::PointerPress;
use beui_view::types::{Direction, FingerClaim, OffsetMove, ScrollPosition, Sides, WheelInput};
use beui_view::types::{Rect, pos2};

use crate::scroll::ScrollRoot;
use crate::value_drag::{ThumbCarry, ValueDrag};

const MINIMUM_THUMB: f32 = 0.08;

/// How long the bar stays fully shown after the offset changes or the pointer
/// leaves it, before fading out over [`SCROLLBAR_FADE_OUT`] on a timer that stops
/// once hidden.
pub const SCROLLBAR_LINGER: Duration = Duration::from_millis(1000);
pub const SCROLLBAR_FADE_OUT: Duration = Duration::from_millis(250);
/// How far short of where the bar starts still counts as short of it.
const START_SLACK: f32 = 0.5;

/// What a [`Scrollbar`] tells its face.
#[derive(Clone, Copy)]
pub struct ScrollbarHandle {
    /// The offsets past where the bar starts (`Scroll`'s `bar_from`), as the scroll of what
    /// lies past it.
    pub position: Memo<ScrollPosition>,
    pub direction: Prop<Direction>,
    /// How far past an end the scroll is pulled (`ScrollOverscrollHandle::pull`).
    pub pull: Memo<f32>,
    /// How much of it shows, from 0 to 1: it fades out once the scroll rests.
    pub visibility: ReadSignal<f32>,
    /// Whether a mouse is over the thumb.
    pub hovered: ReadSignal<bool>,
    pub dragging: ReadSignal<bool>,
    /// Whether a mouse is over the bar, or holds it.
    pub engaged: Memo<bool>,
}

/// Where the thumb of the bar around it is.
#[derive(Clone, Copy)]
struct ScrollbarRoot {
    position: Memo<ScrollPosition>,
    direction: Prop<Direction>,
}

/// Where the thumb starts, as a fraction of the track.
fn thumb_start(position: ScrollPosition) -> f32 {
    thumb_travel(position) * progress(position)
}

fn thumb_rect(rect: Rect, direction: Direction, position: ScrollPosition) -> Rect {
    let length = direction.main(rect.size());
    let start = direction.main(rect.min.to_vec2()) + thumb_start(position) * length;
    let end = start + thumb_length(position) * length;
    match direction {
        Direction::Horizontal => {
            Rect::from_min_max(pos2(start, rect.top()), pos2(end, rect.bottom()))
        }
        Direction::Vertical => {
            Rect::from_min_max(pos2(rect.left(), start), pos2(rect.right(), end))
        }
    }
}

/// The thumb of the [`Scrollbar`] it is placed in: `draw`, given the share of the box it fills
/// that the thumb covers. It is drawn rather than laid out, so scrolling lays nothing out again.
#[component]
pub fn ScrollbarThumb(draw: Prop<Draw>) -> NodeId {
    let ScrollbarRoot {
        position,
        direction,
    } = use_context().expect("a `ScrollbarThumb` is placed in a `Scrollbar`");
    let draw = Prop::dynamic(move || {
        let (position, direction, draw) = (position.get(), direction.get(), draw.get());
        Rc::new(move |painter: &Painter, rect: Rect| {
            let thumb = thumb_rect(rect, direction, position);
            draw(painter, painter.pixel_grid().snap_rect(thumb));
        }) as Draw
    });
    view! {
        <Drawing draw />
    }
}

fn thumb_length(position: ScrollPosition) -> f32 {
    if position.content > 0.0 {
        (position.viewport / position.content).clamp(MINIMUM_THUMB, 1.0)
    } else {
        1.0
    }
}

fn thumb_travel(position: ScrollPosition) -> f32 {
    1.0 - thumb_length(position)
}

fn progress(position: ScrollPosition) -> f32 {
    if position.max_offset() > 0.0 {
        position.clamped() / position.max_offset()
    } else {
        0.0
    }
}

/// The thumb while a pointer holds it.
#[derive(Clone, Copy)]
struct Held {
    /// How far into the thumb it is held, as a fraction of the track.
    at: f32,
    /// Where the drag last put the scroll.
    put: ScrollPosition,
    /// How far rows that landed above have moved the scroll on since the press.
    landed: f32,
}

impl Held {
    /// Goes on from `now`, where the scroll is with what landed above it, so the next move of
    /// the pointer moves it from there.
    fn catch_up(&mut self, now: ScrollPosition) {
        let landed = now.offset - self.put.offset;
        if landed.abs() > START_SLACK {
            self.at += thumb_start(self.put) - thumb_start(now);
            self.landed += landed;
        }
        self.put = now;
    }
}

fn offset_at(position: ScrollPosition, start: f32) -> f32 {
    let travel = thumb_travel(position);
    if travel <= 0.0 {
        return 0.0;
    }
    (start / travel * position.max_offset()).clamp(0.0, position.max_offset())
}

fn over_thumb(position: ScrollPosition, at: f32) -> bool {
    let start = thumb_start(position);
    at >= start && at <= start + thumb_length(position)
}

fn along(direction: &Prop<Direction>, press: PointerPress) -> f32 {
    direction.get_untracked().main(press.fraction)
}

struct Reveal {
    held: Memo<bool>,
    visibility: Signal<f32>,
    poked: Cell<Instant>,
    timer: Cell<Option<Timer>>,
    animation: Cell<Option<Animation>>,
}

impl Reveal {
    fn show(&self) {
        self.fade_to(1.0);
    }

    fn fade_to(&self, visibility: f32) {
        self.visibility.set(visibility);
    }

    fn poke(&self) {
        self.poked.set(now());
        if let Some(animation) = self.animation.get() {
            animation.stop();
        }
        self.show();
        if let Some(timer) = self.timer.get() {
            timer.restart(SCROLLBAR_LINGER);
        }
    }

    fn step(&self) -> Option<Duration> {
        if self.held.get_untracked() {
            self.show();
            return None;
        }
        let elapsed = now().duration_since(self.poked.get());
        if elapsed < SCROLLBAR_LINGER {
            self.show();
            return Some(SCROLLBAR_LINGER - elapsed);
        }
        let fading = (elapsed - SCROLLBAR_LINGER).as_secs_f32() / SCROLLBAR_FADE_OUT.as_secs_f32();
        let visibility = (1.0 - fading).max(0.0);
        self.fade_to(visibility);
        (visibility > 0.0).then_some(Duration::ZERO)
    }
}

/// The bar of the [`Scroll`](crate::Scroll) it is placed in, laid where the caller puts it (an
/// overlay along the scroll's far edge), clear of what covers the scroll at its ends, its
/// [`ScrollbarThumb`] placed in it. It answers the pointer itself: it drags the thumb and pages
/// by the clear part of the viewport towards a press on the track.
///
/// It shows while the scroll moves, while a mouse is near the edge it lies along or on it,
/// and for `SCROLLBAR_LINGER` after. While hidden, or while the content fits, it turns down
/// every point, so a press on a hidden bar reaches the content.
///
/// Where the browser scrolls (the HTML core, without stops) its own bar stands in for this
/// one, in the `scrollbar-color` the scroll inherits, and the face is not built.
#[component]
pub fn Scrollbar(#[prop(children)] face: Render<ScrollbarHandle, NodeId>) -> NodeId {
    let root = ScrollRoot::of("Scrollbar");
    root.bar.add(component_node());
    if root.browser {
        return view! {
            <Frame />
        };
    }
    let direction = root.direction;
    let from = create_memo(move || root.bar_from.get().max(0.0));
    let position = create_memo(move || {
        let from = from.get();
        let position = root.position.get();
        ScrollPosition {
            offset: match from == 0.0 {
                true => position.offset,
                false => (position.offset - from).max(0.0),
            },
            content: (position.content - from).max(0.0),
            ..position
        }
    });
    let hovered = create_signal(false);
    let over_bar = create_signal(false);
    let held = create_signal(false);
    let engaged = create_memo(move || over_bar.get() || held.get());
    let visibility = reveal(root, from, position, engaged);
    let scroll_to =
        move |offset: f32, how| root.scroll_to(offset + from.get_untracked(), how);
    provide_context(ScrollbarRoot {
        position,
        direction,
    });
    let thumb = StoredCell::new(None::<Held>);
    // After each layout, so what the scroll moved by other than the drag is told from the drag.
    create_effect(move || {
        let now = position.get();
        thumb.set(thumb.get().map(|mut held| {
            held.catch_up(now);
            held
        }));
    });
    // A press on the thumb carries it on the board; Escape scrolls back to what was shown where it
    // was pressed.
    let carry = ThumbCarry::new(
        Callback::new(|_: ValueDrag| {}),
        || false,
        (
            move || position.get_untracked().offset,
            move |offset: f32| {
                let landed = thumb.get().map_or(0.0, |held| held.landed);
                scroll_to(offset + landed, OffsetMove::Holds);
            },
        ),
        move |press: PointerPress| {
            let (Some(held), position) = (thumb.get(), position.get_untracked()) else {
                return;
            };
            if position.max_offset() > 0.0 {
                let offset = offset_at(position, along(&direction, press) - held.at);
                let put = ScrollPosition { offset, ..position };
                thumb.set(Some(Held { put, ..held }));
                scroll_to(offset, OffsetMove::Holds);
            }
        },
    );
    let dragging = carry.dragging();

    let face = face.call(ScrollbarHandle {
        position,
        direction,
        pull: root.pull,
        visibility,
        hovered: hovered.read_only(),
        dragging,
        engaged,
    });

    let press = crate::Press::new().on_press(move |press: PointerPress| {
        let position = position.get_untracked();
        if position.max_offset() <= 0.0 {
            return;
        }
        let at = along(&direction, press);
        if over_thumb(position, at) {
            thumb.set(Some(Held {
                at: at - thumb_start(position),
                put: position,
                landed: 0.0,
            }));
            carry.begin();
            return;
        }
        thumb.set(None);
        let page = match at < thumb_start(position) {
            true => -position.clear(),
            false => position.clear(),
        };
        let offset = (position.offset + page).clamp(0.0, position.max_offset());
        scroll_to(offset, OffsetMove::Steps);
    });
    let drag_source = crate::DragSource::new(carry.drag())
        .drag(
            crate::Drag::new().press(
                press
                    .on_pressed_change(move |active: bool| {
                        held.set(active);
                        if !active {
                            carry.active(false);
                        }
                    })
                    .on_cancel(move || carry.cancel()),
            ),
        )
        .lifts_on_press(true)
        .lifts_by_keys(false)
        .node(*&carry.node)
        .build();
    let bar = view! {
        <Interactive
            @node_ref={&drag_source.node()}
            presses={drag_source.presses()}
            every_sample={drag_source.every_sample()}
            on_pointer={drag_source.on_pointer()}
            takes={drag_source.takes(move || FingerClaim::along(direction.get()))}
            on_hover_move={move |press: PointerPress| {
                let position = position.get_untracked();
                let at = along(&direction, press);
                hovered.set(position.max_offset() > 0.0 && over_thumb(position, at));
            }}
            on_hover_change={move |inside: bool| {
                over_bar.set(inside);
                if !inside {
                    hovered.set(false);
                }
            }}
            on_wheel={move |input: WheelInput| root.wheel(input)}
            hit_area={create_memo(move || visibility.get() > 0.0 && position.get().max_offset() > 0.0)}
            children={Some(drag_source.face(face))}
        />
    };
    // Along what of the scroll is clear, so all of it can be seen and taken hold of.
    let covered = create_memo(move || root.position.get().covered);
    let padding = Prop::dynamic(move || {
        let (start, end) = covered.get();
        match direction.get() {
            Direction::Horizontal => Sides::new(start, 0.0, end, 0.0),
            Direction::Vertical => Sides::new(0.0, start, 0.0, end),
        }
    });
    view! {
        <Frame padding>{bar}</Frame>
    }
}

/// How much of the bar shows: all of it as the offset moves and while it is held in sight, then
/// fading out.
fn reveal(
    root: ScrollRoot,
    from: Memo<f32>,
    position: Memo<ScrollPosition>,
    engaged: Memo<bool>,
) -> ReadSignal<f32> {
    let reveal = store(Reveal {
        held: create_memo(move || root.near.get() || engaged.get()),
        visibility: create_signal(0.0),
        poked: Cell::new(now()),
        timer: Cell::default(),
        animation: Cell::default(),
    });
    let animation = create_animation(
        move |_| reveal.value().step().is_some(),
        move || {
            if !reveal.value().held.get_untracked() {
                reveal.value().fade_to(0.0);
            }
        },
    );
    reveal.with(|reveal| reveal.animation.set(Some(animation)));
    let fading = create_timer(move || {
        if !reveal.value().held.get_untracked() {
            animation.start();
            if animation.running() && reveal.value().step().is_none() {
                animation.finish();
            }
        }
        None
    });
    reveal.with(|reveal| reveal.timer.set(Some(fading)));
    let moved = Cell::new(None::<f32>);
    create_effect(move || {
        if root.reported().with(Option::is_none) {
            return;
        }
        let at = position.get().offset + root.pull.get();
        // At or short of `bar_from` there is no bar: what lies past it is not being scrolled
        // (a sheet's grip lowering it).
        let short = root.position.get().offset < from.get() + START_SLACK;
        if short && from.get() > 0.0 {
            moved.set(Some(at));
            untrack(|| reveal.value().fade_to(0.0));
            return;
        }
        if moved.replace(Some(at)).is_some_and(|was| was != at) {
            reveal.value().poke();
        }
    });
    create_effect(move || {
        let held = reveal.with(|reveal| reveal.held.get());
        match held {
            true => {
                reveal.value().show();
                fading.stop();
                animation.stop();
            }
            false => {
                if reveal.with(|reveal| reveal.visibility.get_untracked()) > 0.0 {
                    reveal.value().poke();
                }
            }
        }
    });
    reveal.with(|reveal| reveal.visibility.read_only())
}
