//! Which open layer an Escape, a back gesture or a press outside goes to: the policy of the
//! layer stack, as plain logic. Unstyled's `layer_stack` calls `targets` itself, over its own
//! record of the layers it opened (their policy, whether they may close, its back handlers)
//! joined with the core's facts (`beui::layers::open_layers`, `layer_containing`). The core
//! keeps the mechanisms (stacking, inertness, focus containment), reports what happened and
//! never calls this.

use beui_view::types::{BackReach, InertBelow};

/// How an open layer treats input around it, and so what closes it: the policy word unstyled's
/// layers take, which sets the mechanisms a core keeps (`InertBelow`, whether the layer takes
/// input) and what the policy below decides.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub enum LayerPolicy {
    /// Takes no input at all (a tooltip, a drag preview).
    Inert,
    /// Takes the pointer where its content is; everything around stays live (a window, a
    /// toast, a popover).
    Pass,
    /// Modal to the node it hangs from alone: a press there asks the layer to close, the
    /// focus cannot enter it and assistive technology skips it; everything else stays
    /// live (a modal `DockDialog`).
    BlocksParent,
    /// A press anywhere outside is shut out and asks the layer to close, and nothing
    /// beneath is hovered (a menu, a dialog). With a scrim it is modal to assistive technology
    /// too: what it covers is hidden and an `Embed` beneath hears it is inert.
    #[default]
    BlocksAll,
}

impl LayerPolicy {
    /// What the layer makes inert beneath it.
    pub fn inert_below(self) -> InertBelow {
        match self {
            LayerPolicy::Inert | LayerPolicy::Pass => InertBelow::Nothing,
            LayerPolicy::BlocksParent => InertBelow::Owner,
            LayerPolicy::BlocksAll => InertBelow::Everything,
        }
    }

    /// Whether the layer takes input itself.
    pub fn takes_input(self) -> bool {
        self != LayerPolicy::Inert
    }

    /// The policy word for a layer given these mechanisms: what a layer no policy owns acts as.
    pub fn of(inert_below: InertBelow, takes_input: bool) -> LayerPolicy {
        match (takes_input, inert_below) {
            (false, _) => LayerPolicy::Inert,
            (true, InertBelow::Nothing) => LayerPolicy::Pass,
            (true, InertBelow::Owner) => LayerPolicy::BlocksParent,
            (true, InertBelow::Everything) => LayerPolicy::BlocksAll,
        }
    }
}

/// One open layer as the layer stack sees it, in stacking order: index 0 is the base layer (the
/// window's own content), and each later one sits above those before it. `parent` comes from
/// the core's facts; the rest is the layer stack's own record.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct LayerFacts {
    /// The layer it was opened from (a submenu's menu), whose Escape it passes on to.
    pub parent: Option<usize>,
    pub policy: LayerPolicy,
    /// Whether it may be asked to close: a layer that is not stays open on Escape, back and a
    /// press outside, and lets Escape go on to its parent.
    pub dismissable: bool,
    /// The innermost enabled back handler the layer stack holds in it (`on_back` or
    /// `steps_back`), which a back gesture reaches before the layer itself.
    pub back_handler: Option<u64>,
    /// The innermost of `on_back` alone, which a dismissal reaches before the layer itself: it
    /// passes the steps within the layer.
    pub dismiss_handler: Option<u64>,
    /// How back reaches it from the top-level window the person is in.
    pub reach: BackReach,
}

/// What happened, from a core report (or, for `Asked`, from `dismiss_layer`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum LayerEvent {
    /// Escape was pressed, `from` the layer the focus is in (or that takes the keyboard).
    Escape { from: usize },
    /// A back gesture started, or back was invoked at once.
    Back,
    /// A press landed outside these open layers, each of which hears it.
    PressOutside { layers: Vec<usize> },
    /// Something asked this layer to close (`dismiss_layer`).
    Asked { layer: usize },
}

/// Where a dismissal goes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Target {
    /// A back handler, which hears the gesture (or `Invoked`) instead of its layer closing.
    Handler(u64),
    /// The layer itself, asked to close.
    Layer(usize),
}

/// The targets `event` goes to among `layers`, in the order they hear it: none, one, or for a
/// press outside, one per layer it reaches.
pub fn targets(event: &LayerEvent, layers: &[LayerFacts]) -> Vec<Target> {
    match event {
        LayerEvent::Escape { from } => escape(*from, layers).into_iter().collect(),
        LayerEvent::Back => back(layers).into_iter().collect(),
        LayerEvent::PressOutside { layers: pressed } => pressed
            .iter()
            .filter_map(|layer| asked(*layer, layers))
            .collect(),
        LayerEvent::Asked { layer } => asked(*layer, layers).into_iter().collect(),
    }
}

/// A layer asked to close: its dismiss handler hears it first, else it closes if it may.
fn asked(index: usize, layers: &[LayerFacts]) -> Option<Target> {
    let layer = layers.get(index)?;
    if !layer.dismissable || index == 0 {
        return None;
    }
    Some(match layer.dismiss_handler {
        Some(handler) => Target::Handler(handler),
        None => Target::Layer(index),
    })
}

/// Escape closes the nearest dismissable layer from the focus outwards, through the layers
/// each was opened from; it never closes the base layer.
fn escape(from: usize, layers: &[LayerFacts]) -> Option<Target> {
    let mut current = Some(from);
    while let Some(index) = current.filter(|index| *index > 0) {
        let layer = layers.get(index)?;
        if layer.dismissable {
            return asked(index, layers);
        }
        current = layer.parent;
    }
    None
}

/// Back goes to the topmost layer that takes input in the window the person is in: its back handler, or the layer if it may
/// close. A layer that blocks everything beneath stops it there; the base layer's back
/// handlers hear what reaches it.
fn back(layers: &[LayerFacts]) -> Option<Target> {
    for (index, layer) in layers.iter().enumerate().rev() {
        if layer.policy == LayerPolicy::Inert || layer.reach == BackReach::Elsewhere {
            continue;
        }
        if let Some(handler) = layer.back_handler {
            return Some(Target::Handler(handler));
        }
        if layer.reach == BackReach::Window {
            return None;
        }
        if index > 0 && layer.dismissable {
            return Some(Target::Layer(index));
        }
        if layer.policy == LayerPolicy::BlocksAll {
            return None;
        }
    }
    None
}

#[cfg(test)]
mod tests;
