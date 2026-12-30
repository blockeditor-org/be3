//! The colours a browser draws its own scroll bars and fields in: natively beui draws both, so
//! each gives its child back.

#[cfg(beui_html)]
mod html;
#[cfg(not(beui_html))]
mod native;

#[cfg(beui_html)]
pub(crate) use html::*;
#[cfg(not(beui_html))]
pub(crate) use native::*;
