use accesskit::{Node, Role};

use beui_view::primitives::*;
use beui_view::types::PointerPress;
use beui_view::reactive::NodeId;
use beui_view::reactive::*;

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
    pub bars: Memo<Vec<ChartBar>>,
    /// How many places the bars stand in, the newest at the right: more than the bars leaves
    /// places at the left empty.
    pub slots: Memo<usize>,
    /// The bar picked (a click, or the arrow keys), kept while it is among the bars.
    pub picked: Binding<Option<u64>>,
    /// The bar under the pointer.
    pub hovered: ReadSignal<Option<u64>>,
    /// The bar to tell of: the one hovered, else the one picked, else the newest.
    pub shown: Memo<Option<u64>>,
    pub focused: ReadSignal<bool>,
}

/// The place in `slots` a bar at `index` of `count` stands in, the newest at the right.
pub fn bar_slot(index: usize, count: usize, slots: usize) -> usize {
    slots.max(count) - count + index
}

/// A chart of bars, each a stack of one value per series, that a pointer or the arrow keys pick
/// one of. It draws nothing: its face, handed the handle, does.
#[component]
pub fn BarChart(
    bars: Prop<Vec<ChartBar>>,
    #[prop(default = 0)] slots: Prop<usize>,
    picked: Binding<Option<u64>>,
    label: Prop<String>,
    /// What a screen reader says of a bar, by its key.
    text: Callback<u64, String>,
    #[prop(children)] content: Render<BarChartHandle, NodeId>,
) -> NodeId {
    let bars = create_memo(move || bars.get());
    let slots = create_memo(move || slots.get());
    let hovered = create_signal(None::<u64>);
    let focused = create_signal(false);
    let shown = create_memo(move || {
        let wanted = hovered.get().or(picked.get());
        bars.with(|bars| {
            wanted
                .filter(|key| bars.iter().any(|bar| bar.key == *key))
                .or_else(|| bars.last().map(|bar| bar.key))
        })
    });
    let at = move |fraction: f32| {
        bars.with_untracked(|bars| {
            let slots = slots.get_untracked().max(bars.len());
            let slot = ((fraction.clamp(0.0, 1.0) * slots as f32) as usize).min(slots.checked_sub(1)?);
            let index = slot.checked_sub(slots - bars.len())?;
            bars.get(index).map(|bar| bar.key)
        })
    };
    let step = move |delta: f32| {
        let next = bars.with_untracked(|bars| {
            let last = bars.len().checked_sub(1)?;
            let index = picked
                .get_untracked()
                .and_then(|key| bars.iter().position(|bar| bar.key == key))
                .unwrap_or(last);
            let next = match delta < 0.0 {
                true => index.saturating_sub(1),
                false => (index + 1).min(last),
            };
            Some(bars[next].key)
        });
        if next.is_some() {
            picked.set(next);
        }
    };
    let text = text.clone();
    component_accessibility(create_memo(move || {
        let mut node = Node::new(Role::Figure);
        node.set_label(label.get());
        if let Some(key) = shown.get() {
            node.set_value(text.call(key));
        }
        node
    }));
    let face = content.call(BarChartHandle {
        bars,
        slots,
        picked,
        hovered: hovered.read_only(),
        shown,
        focused: focused.read_only(),
    });
    view! {
        <Interactive
            focusable=true
            on_focus_change={focused}
            on_hover_move={move |press: PointerPress| hovered.set(at(press.fraction.x))}
            on_hover_change={move |hovering: bool| {
                if !hovering {
                    hovered.set(None);
                }
            }}
            on_click_at={move |press: PointerPress| picked.set(at(press.fraction.x))}
            on_step={step}
            children={face}
        />
    }
}
