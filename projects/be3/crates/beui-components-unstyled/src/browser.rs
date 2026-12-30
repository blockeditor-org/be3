//! What a component leaves to the browser's own elements where it has them: with the HTML core
//! they are built through the platform escape, natively each gives back what it was to hold
//! (projects/be3/decisions/beui_platform_escape_only_for_browser_elements.md).

use std::cell::RefCell;

use beui_view::reactive::Stored;

#[cfg(beui_html)]
mod html;
#[cfg(not(beui_html))]
mod native;

#[cfg(beui_html)]
pub(crate) use html::*;
#[cfg(not(beui_html))]
pub(crate) use native::*;

/// The element a component built, for what only the browser knows of it.
pub(crate) type HeldElement = Stored<RefCell<Option<Element>>>;
