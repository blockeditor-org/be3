//! `Kept` for beui's nodes: [`beui_tree::keep::kept`], shown through a `Portal`.

use crate::components::portal::PortalProps;
use crate::contract::{Active, Backend};
use crate::reactive::{Build, KeepAliveHandle, KeptKey, NodeId, component};
pub use beui_tree::reactive::KeepAlive;

/// A subtree its `KeepAlive` keeps by `key` (without one, the one unkeyed subtree of that
/// `KeepAlive`): built the first time, shown here through a portal, and kept, paused, after
/// this `Kept` goes, until another `Kept` with that key shows it again. Inside it,
/// `kept_shown()` says whether it is shown, so what it holds outside itself (a dock it
/// joined) lets go while it is hidden. It reads the context around the `Kept` showing it: what
/// it reads while it builds comes from the `Kept` that first built it. A `Kept` inside another
/// one's subtree pauses with it. Given `within` (`keep_alive()` read inside another
/// `KeepAlive`), it shows what that `KeepAlive` keeps, from outside its subtree.
#[component]
pub fn Kept<K>(
    key: K,
    within: Option<KeepAliveHandle>,
    #[prop(children)] content: Build<NodeId>,
) -> NodeId
where
    K: KeptKey,
{
    let lend = |node| Active::portal(PortalProps { node });
    match within {
        Some(within) => beui_tree::keep::kept_within(within, key.into_any_key(), content, lend),
        None => beui_tree::keep::kept(key.into_any_key(), content, lend),
    }
}
