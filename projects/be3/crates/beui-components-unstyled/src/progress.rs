use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use accesskit::{Node, Role};

use beui_view::reactive::NodeId;
use beui_view::reactive::*;

const PERIOD: f32 = 1.2;
const TICK: Duration = Duration::from_millis(16);
const RESTING_PHASE: f32 = 0.5;

pub struct ProgressHandle {
    pub value: Memo<Option<f32>>,
    pub phase: ReadSignal<f32>,
}

/// A progress indicator; `None` is indeterminate (busy, with a sweeping phase).
///
/// The sweep runs only while the bar is laid out (`component_placed`) and motion
/// is animated, and ticks from a timer a frame's time apart rather than an
/// animation, so a driven program can still settle while it shows.
#[component]
pub fn Progress(
    value: Prop<Option<f32>>,
    #[prop(default = String::new())] label: Prop<String>,
    /// The most the value goes to (past 1 for a volume boosted past full); more is held
    /// at this.
    #[prop(default = 1.0)]
    most: Prop<f32>,
    #[prop(children)] content: Render<ProgressHandle, NodeId>,
) -> NodeId {
    let most = create_memo(move || most.get().max(0.0));
    let value = create_memo(move || value.get().map(|value| value.clamp(0.0, most.get())));
    let indeterminate = create_memo(move || value.with(Option::is_none));
    let phase = create_signal(RESTING_PHASE);
    component_accessibility(create_memo(move || {
        let mut node = Node::new(Role::ProgressIndicator);
        let label = label.get();
        if !label.is_empty() {
            node.set_label(label);
        }
        match value.get() {
            Some(value) => {
                node.set_numeric_value(value.into());
                node.set_min_numeric_value(0.0);
                node.set_max_numeric_value(most.get().into());
            }
            None => node.set_busy(),
        }
        node
    }));
    let placed = component_placed();
    let started = Rc::new(Cell::new(now()));
    let restarted = Rc::clone(&started);
    let ticking = create_timer(move || {
        if !placed.get_untracked() {
            return None;
        }
        let elapsed = now().saturating_duration_since(started.get());
        phase.set((elapsed.as_secs_f32() / PERIOD).fract());
        Some(TICK)
    });
    let preferences = use_preferences();
    let animates = create_memo(move || preferences.get().motion.animates());
    create_effect(move || {
        if indeterminate.get() && placed.get() && animates.get() {
            if !ticking.running() {
                restarted.set(now());
                ticking.start(Duration::ZERO);
            }
        } else {
            ticking.stop();
            phase.set(RESTING_PHASE);
        }
    });
    content.call(ProgressHandle {
        value,
        phase: phase.read_only(),
    })
}
