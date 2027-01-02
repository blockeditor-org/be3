//! How a scroll that went somewhere someone asked to see shows it, as natively
//! (`beui_types::Jump`): two copies of what it holds, as far as it shows, one of it as it was and one of it
//! as it is, move over it, while what it holds is drawn at opacity 0 (`[data-beui-lent]`), at its place, and keeps its
//! input, its focus and its measures.

use beui_types::{Direction, KeyPress};

use crate::node::NodeId;

/// Whether the browser does something with `press` where the keyboard is, before a scroll around it
/// would scroll: a field is typed in, a button pressed, and a selection carried on.
pub fn taken(press: KeyPress) -> bool {
    #[cfg(target_arch = "wasm32")]
    return web::taken(press);
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = press;
        false
    }
}

/// The element of `scroll` is laid out: from the next frame on it shows how it goes anywhere.
pub fn stands(scroll: NodeId) {
    #[cfg(target_arch = "wasm32")]
    if let Some(element) = crate::dom::element(scroll) {
        web::stands(&element);
    }
    #[cfg(not(target_arch = "wasm32"))]
    let _ = scroll;
}

/// The element of `scroll`, which was at `from` along `direction`, was scrolled to somewhere someone
/// asked to see: shows how it went, unless it keeps up with a hand.
pub fn show(scroll: NodeId, direction: Direction, from: f32) {
    #[cfg(target_arch = "wasm32")]
    if let Some(element) = crate::dom::element(scroll) {
        web::show(&element, direction == Direction::Horizontal, from);
    }
    #[cfg(not(target_arch = "wasm32"))]
    let _ = (scroll, direction, from);
}

#[cfg(target_arch = "wasm32")]
pub(crate) use web::{Around, focused, step, watch_document};

#[cfg(target_arch = "wasm32")]
mod picture;
#[cfg(target_arch = "wasm32")]
mod web;
