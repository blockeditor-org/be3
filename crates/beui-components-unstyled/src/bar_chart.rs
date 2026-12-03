use std::rc::Rc;

use accesskit::{Node, Role};

use beui_view::primitives::*;
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::{Key, KeyPress, PointerPress};

/// One bar of a `BarChart`: its key, which names it while the bars around it come and go, and
/// the value of each series stacked in it from the baseline up.
#[derive(Clone, Debug, PartialEq)]
pub struct ChartBar {
    pub key: u64,
    pub values: Vec<f32>,
}

impl ChartBar {
    /// The bar's height: its values stacked.
    pub fn total(&self) -> f32 {
        self.values.iter().sum()
    }
}

/// What a `BarChart`'s face draws from.
#[derive(Clone, Copy)]
pub struct BarChartHandle {
    pub bars: Memo<Rc<[ChartBar]>>,
    /// How many places the bars stand in, the newest at the right: more than the bars leaves
    /// places at the left empty.
    pub slots: Memo<usize>,
    /// The bar picked (a click, or the keys), kept while it is among the bars.
    pub picked: Binding<Option<u64>>,
    /// The bar under the pointer.
    pub hovered: Memo<Option<u64>>,
    /// The bar to tell of: the one hovered, else the one picked, else the newest.
    pub shown: Memo<Option<u64>>,
    pub focused: ReadSignal<bool>,
}

/// The place in `slots` a bar at `index` of `count` stands in, the newest at the right.
pub fn bar_slot(index: usize, count: usize, slots: usize) -> usize {
    slots.max(count) - count + index
}

/// The key of the bar standing at `fraction` of the chart's width, if a bar stands there.
fn bar_at(bars: &[ChartBar], slots: usize, fraction: f32) -> Option<u64> {
    let slots = slots.max(bars.len());
    let slot = ((fraction.clamp(0.0, 1.0) * slots as f32) as usize).min(slots.checked_sub(1)?);
    let index = slot.checked_sub(slots - bars.len())?;
    bars.get(index).map(|bar| bar.key)
}

/// A chart of bars, each a stack of one value per series, that a pointer or the keys pick one
/// of: a click or the arrow keys pick a bar, Home and End the oldest and the newest, and
/// Escape, or Right past the newest, lets the pick go. It is a slider over the bars to a screen
/// reader, its value the bar told of. It draws nothing: its face, handed the handle, does.
#[component]
pub fn BarChart(
    bars: Prop<Rc<[ChartBar]>>,
    #[prop(default = 0)] slots: Prop<usize>,
    picked: Binding<Option<u64>>,
    label: Prop<String>,
    /// What a screen reader says of a bar, by its key.
    text: Callback<u64, String>,
    /// The bar under the pointer, as it changes: `None` once the pointer is over none.
    on_hover_change: Callback<Option<u64>>,
    #[prop(children)] content: Render<BarChartHandle, NodeId>,
) -> NodeId {
    let bars = create_memo(move || bars.get());
    let slots = create_memo(move || slots.get());
    // Where the pointer is across the chart; the bar under it follows the bars as they move.
    let pointer = create_signal(None::<f32>);
    let hovered = create_memo(move || {
        let fraction = pointer.get()?;
        bars.with(|bars| bar_at(bars, slots.get(), fraction))
    });
    create_effect(move || {
        let key = hovered.get();
        untrack(|| on_hover_change.call(key));
    });
    let focused = create_signal(false);
    let shown = create_memo(move || {
        let wanted = [hovered.get(), picked.get()];
        bars.with(|bars| {
            wanted
                .into_iter()
                .flatten()
                .find(|key| bars.iter().any(|bar| bar.key == *key))
                .or_else(|| bars.last().map(|bar| bar.key))
        })
    });
    let at = move |fraction: f32| {
        bars.with_untracked(|bars| bar_at(bars, slots.get_untracked(), fraction))
    };
    // Left from the newest, or from none picked, picks the bar before it; Right past the newest
    // lets the pick go, so the newest is told of again as bars arrive.
    let step = move |delta: f32| {
        let next = bars.with_untracked(|bars| {
            let last = bars.len().checked_sub(1)?;
            let index = picked
                .get_untracked()
                .and_then(|key| bars.iter().position(|bar| bar.key == key));
            match (delta < 0.0, index) {
                (true, index) => Some(bars[index.unwrap_or(last).saturating_sub(1)].key),
                (false, Some(index)) if index < last => Some(bars[index + 1].key),
                (false, _) => None,
            }
        });
        if picked.get_untracked() != next {
            picked.set(next);
        }
    };
    let key = move |press: KeyPress| {
        if press.modifiers.ctrl || press.modifiers.alt || press.modifiers.shift {
            return false;
        }
        let next = match press.key {
            Key::Home => bars.with_untracked(|bars| bars.first().map(|bar| bar.key)),
            Key::End => bars.with_untracked(|bars| bars.last().map(|bar| bar.key)),
            // With nothing picked, Escape is left to whatever holds the chart.
            Key::Escape if picked.get_untracked().is_some() => None,
            _ => return false,
        };
        if press.pressed && picked.get_untracked() != next {
            picked.set(next);
        }
        true
    };
    let text = text.clone();
    component_accessibility(create_memo(move || {
        let mut node = Node::new(Role::Slider);
        node.set_label(label.get());
        if let Some(key) = shown.get() {
            node.set_value(text.call(key));
            bars.with(|bars| {
                if let Some(index) = bars.iter().position(|bar| bar.key == key) {
                    node.set_numeric_value(index as f64 + 1.0);
                    node.set_min_numeric_value(1.0);
                    node.set_max_numeric_value(bars.len() as f64);
                    node.set_numeric_value_step(1.0);
                }
            });
        }
        node
    }));
    let face = content.call(BarChartHandle {
        bars,
        slots,
        picked,
        hovered,
        shown,
        focused: focused.read_only(),
    });
    let press = crate::Press::new()
        .on_click_at(move |press: PointerPress| picked.set(at(press.fraction.x)));
    view! {
        <Interactive
            focusable=true
            on_focus_change={focused}
            on_hover_move={move |press: PointerPress| pointer.set(Some(press.fraction.x))}
            on_hover_change={move |hovering: bool| {
                if !hovering {
                    pointer.set(None);
                }
            }}
            presses={press.presses()}
            on_pointer={press.on_pointer()}
            on_step={step}
            on_key={key}
            children={face}
        />
    }
}
