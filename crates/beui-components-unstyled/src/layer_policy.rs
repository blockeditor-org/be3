//! Which open layer an Escape, a back gesture or a press outside goes to: the policy of the
//! layer stack, as plain logic over what the core reports of its layers. The core keeps the
//! mechanisms (stacking, inertness, focus containment) and reports; this decides.

use beui_view::types::LayerPolicy;

/// What the core reports of one open layer, in stacking order: index 0 is the base layer (the
/// window's own content), and each later one sits above those before it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct LayerFacts {
    /// The layer it was opened from (a submenu's menu), whose Escape it passes on to.
    pub parent: Option<usize>,
    pub policy: LayerPolicy,
    /// Whether it may be asked to close: a layer that is not stays open on Escape, back and a
    /// press outside, and lets Escape go on to its parent.
    pub dismissable: bool,
    /// The innermost enabled back handler in it (`BackHandler`), which a back gesture and a
    /// dismissal reach before the layer itself.
    pub back_handler: Option<u64>,
}

/// What happened, as the core reports it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum LayerEvent {
    /// Escape was pressed, `from` the layer the focus is in (or that takes the keyboard).
    Escape { from: usize },
    /// A back gesture started, or back was invoked at once.
    Back,
    /// A press landed outside these open layers, each of which hears it.
    PressOutside { layers: Vec<usize> },
    /// Something asked this layer to close (`TreeNode::dismiss_overlay`).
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

/// A layer asked to close: its back handler hears it first, else it closes if it may.
fn asked(index: usize, layers: &[LayerFacts]) -> Option<Target> {
    let layer = layers.get(index)?;
    if !layer.dismissable || index == 0 {
        return None;
    }
    Some(match layer.back_handler {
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

/// Back goes to the topmost layer that takes input: its back handler, or the layer if it may
/// close. A layer that blocks everything beneath stops it there; the base layer's back
/// handlers hear what reaches it.
fn back(layers: &[LayerFacts]) -> Option<Target> {
    for (index, layer) in layers.iter().enumerate().rev() {
        if layer.policy == LayerPolicy::Inert {
            continue;
        }
        if let Some(handler) = layer.back_handler {
            return Some(Target::Handler(handler));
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
