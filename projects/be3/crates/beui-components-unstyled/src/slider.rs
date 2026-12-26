use std::cell::Cell;
use std::rc::Rc;

use accesskit::{Node, Role};

use beui_view::types::{CursorIcon, Direction, FingerClaim, Key, KeyPress, PointerPress};

use beui_view::primitives::*;
use beui_view::reactive::NodeId;
use beui_view::reactive::*;

use crate::value_drag::{ThumbCarry, ValueDrag};

const STEP: f32 = 0.05;
const PAGE_STEPS: f32 = 4.0;
const STRAIGHT: f32 = 1.0;
const CURVE_TOLERANCE: f32 = 0.001;

/// How a slider spreads its range along the track. `Midpoint(value)` curves it
/// exponentially so the track's centre reads `value`; a midpoint outside the range,
/// or at the range's centre, leaves it linear. Dragging, the knob's position and
/// keyboard steps all go through the curve, so keys move finely near the fine end.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum SliderScale {
    #[default]
    Linear,
    Midpoint(f32),
}

impl SliderScale {
    pub fn value_at(self, fraction: f32, min: f32, max: f32) -> f32 {
        let fraction = curved(fraction.clamp(0.0, 1.0), self.base(min, max));
        (min + (max - min) * fraction).clamp(min.min(max), max.max(min))
    }

    pub fn fraction_of(self, value: f32, min: f32, max: f32) -> f32 {
        let span = (max - min).max(f32::MIN_POSITIVE);
        let fraction = ((value - min) / span).clamp(0.0, 1.0);
        straightened(fraction, self.base(min, max))
    }

    fn base(self, min: f32, max: f32) -> f32 {
        let Self::Midpoint(midpoint) = self else {
            return STRAIGHT;
        };
        let below = midpoint - min;
        let above = max - midpoint;
        if below <= 0.0 || above <= 0.0 {
            return STRAIGHT;
        }
        let base = (above / below).powi(2);
        if base.is_finite() && base > 0.0 && (base - STRAIGHT).abs() > CURVE_TOLERANCE {
            base
        } else {
            STRAIGHT
        }
    }
}

pub struct SliderHandle {
    pub value: Binding<f32>,
    pub fraction: Memo<f32>,
    pub dragging: ReadSignal<bool>,
    pub focused: ReadSignal<bool>,
    pub disabled: Memo<bool>,
}

/// A value from `min` to `max` (0 to 1 by default) along a track.
///
/// Right/Up step it up and Left/Down down by 5% of the track, Page Up/Down by
/// 20%, and Home/End reach `min` and `max`. A curved `scale` keeps those steps
/// even along the track rather than in value.
#[component]
pub fn Slider(
    #[prop(default = ComponentRef::new())] api: ComponentRef<SliderApi>,
    value: Binding<f32>,
    #[prop(default = 0.0)] min: f32,
    #[prop(default = 1.0)] max: f32,
    #[prop(default = SliderScale::Linear)] scale: SliderScale,
    #[prop(default = 0.0)] thumb: f32,
    #[prop(default = String::new())] label: Prop<String>,
    #[prop(default = false)] disabled: Prop<bool>,
    #[prop(children)] face: Option<Render<SliderHandle, NodeId>>,
    on_drag_change: Callback<ValueDrag>,
    on_focus_change: Callback<bool>,
    accessibility: Option<Prop<Node>>,
) -> NodeId {
    let current = create_memo(move || value.get().clamp(min, max));
    let fraction = create_memo(move || scale.fraction_of(current.get(), min, max));
    let focused = create_signal(false);
    let disabled = create_memo(move || disabled.get());

    let accessibility = crate::labelled_node(Role::Slider, accessibility, label);
    component_accessibility(create_memo(move || {
        let mut node = accessibility.get();
        let value = current.get();
        node.set_numeric_value(value.into());
        node.set_min_numeric_value(min.into());
        node.set_max_numeric_value(max.into());
        node.set_numeric_value_step(step_size(scale, value, min, max).into());
        if disabled.get() {
            node.set_disabled();
        } else {
            node.clear_disabled();
        }
        node
    }));

    let asked = StoredCell::new(None::<(f32, f32)>);
    let set_value = move |next: f32| {
        if disabled.get_untracked() {
            return;
        }
        let next = next.clamp(min, max);
        let shown = current.get_untracked();
        if shown == next || asked.get() == Some((shown, next)) {
            return;
        }
        asked.set(Some((shown, next)));
        value.set(next);
    };
    let grab = Rc::new(Cell::new(0.0f32));
    let press_grab = grab.clone();
    let dragged_to = move |press: PointerPress| {
        let travel = press.size.x - thumb;
        match travel > 0.0 {
            true => (press.local.x + grab.get() - thumb / 2.0) / travel,
            false => press.fraction.x,
        }
    };
    let jump_to = dragged_to.clone();
    let carry = ThumbCarry::new(
        on_drag_change,
        move || disabled.get_untracked(),
        // A put-down writes back the value as it was, even one outside the range.
        (
            move || value.get_untracked(),
            move |start: f32| {
                if value.get_untracked() != start {
                    value.set(start);
                }
            },
        ),
        move |press: PointerPress| set_value(scale.value_at(dragged_to(press), min, max)),
    );
    // A press off the thumb jumps there, after the drag is reported begun.
    let grabbed = move |press: PointerPress| {
        let travel = (press.size.x - thumb).max(0.0);
        let centre = thumb / 2.0 + fraction.get_untracked() * travel;
        let on_thumb = thumb > 0.0 && (press.local.x - centre).abs() <= thumb / 2.0;
        press_grab.set(if on_thumb {
            centre - press.local.x
        } else {
            0.0
        });
        carry.begin();
        if !on_thumb {
            set_value(scale.value_at(jump_to(press), min, max));
        }
    };
    let face = face.map(|build| {
        build.call(SliderHandle {
            value,
            fraction,
            dragging: carry.dragging(),
            focused: focused.read_only(),
            disabled,
        })
    });

    api.fill(SliderApi(value));

    let tab_stop = create_memo(move || !disabled.get());
    let press = crate::Press::new().on_press(grabbed);
    let drag_source = crate::DragSource::new(carry.drag())
        .drag(
            crate::Drag::new().press(
                press
                    .on_pressed_change(move |active: bool| carry.active(active))
                    .on_cancel(move || carry.cancel()),
            ),
        )
        .focusable(true)
        .lifts_on_press(true)
        .lifts_by_keys(false)
        .node(*&carry.node)
        .build();
    view! {
        <Interactive
            @node_ref={&drag_source.node()}
            presses={drag_source.presses()}
            every_sample={drag_source.every_sample()}
            on_pointer={drag_source.on_pointer()}
            takes={drag_source.takes(FingerClaim::along(Direction::Horizontal))}
            on_key={drag_source.on_key(move |press: KeyPress| {
                if press.modifiers.ctrl || press.modifiers.alt {
                    return false;
                }
                let value = current.get_untracked();
                let next = match press.key {
                    Key::Home => min,
                    Key::End => max,
                    Key::PageDown => stepped(scale, value, -STEP * PAGE_STEPS, min, max),
                    Key::PageUp => stepped(scale, value, STEP * PAGE_STEPS, min, max),
                    _ => return false,
                };
                if press.pressed {
                    set_value(next);
                }
                true
            })}
            focusable=true
            tab_stop={tab_stop}
            on_focus_change={move |next: bool| {
                focused.set(next);
                on_focus_change.call(next);
            }}
            on_step={move |delta: f32| {
                let value = current.get_untracked();
                set_value(stepped(scale, value, delta * STEP, min, max));
            }}
            cursor=CursorIcon::PointingHand
            children={Some(drag_source.face(face))}
        />
    }
}

fn curved(fraction: f32, base: f32) -> f32 {
    if base == STRAIGHT {
        return fraction;
    }
    ((base.powf(fraction) - 1.0) / (base - 1.0)).clamp(0.0, 1.0)
}

fn straightened(fraction: f32, base: f32) -> f32 {
    if base == STRAIGHT {
        return fraction;
    }
    (fraction.mul_add(base - 1.0, 1.0).ln() / base.ln()).clamp(0.0, 1.0)
}

fn stepped(scale: SliderScale, value: f32, delta: f32, min: f32, max: f32) -> f32 {
    scale.value_at(scale.fraction_of(value, min, max) + delta, min, max)
}

fn step_size(scale: SliderScale, value: f32, min: f32, max: f32) -> f32 {
    let up = stepped(scale, value, STEP, min, max) - value;
    let down = value - stepped(scale, value, -STEP, min, max);
    up.max(down).max(0.0)
}

#[cfg(test)]
mod tests;

#[derive(Clone, Copy)]
pub struct SliderApi(Binding<f32>);

impl SliderApi {
    pub fn value(&self) -> Binding<f32> {
        self.0
    }
}
