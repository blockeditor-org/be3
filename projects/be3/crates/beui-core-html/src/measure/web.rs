use beui_types::{Rect, Vec2, pos2, vec2};
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Element, HtmlElement};

use super::{MOVES, SCALES};
use crate::node::NodeId;

/// The elements that move or scale what they hold, looked at once each while one pass measures what
/// is in them.
#[derive(Default)]
pub(super) struct Spaces {
    known: js_sys::Map,
    spaces: Vec<Space>,
}

/// How what an element holds is shown.
#[derive(Clone, Copy)]
struct Space {
    /// How much larger than it is laid out.
    shown: f64,
    /// How much larger still the items of the canvas around it are shown that scale.
    zoom: f64,
    mover: Option<Mover>,
}

/// The nearest element around that moves what it holds.
#[derive(Clone, Copy)]
struct Mover {
    /// Its corner on the page, and how far it is scrolled, in its own units.
    corner: (f64, f64),
    scrolled: (f64, f64),
    /// How large one unit of what it holds is on the page.
    unit: f64,
}

const PAGE: Space = Space {
    shown: 1.0,
    zoom: 1.0,
    mover: None,
};

impl Spaces {
    /// Where `node` is laid out in the nearest element above it that moves what it holds, or in the
    /// window from an overlay on, which nothing around it moves.
    pub(super) fn own_rect(&mut self, node: NodeId) -> Option<Rect> {
        let window = super::window_rect(node)?;
        let element: Element = crate::dom::dom(crate::document::boxed(node)?)?
            .dyn_into()
            .ok()?;
        let space = self.around(&element);
        let bounds = element.get_bounding_client_rect();
        let size = laid_size(&element, (bounds.width(), bounds.height()), space.shown);
        let at = match space.mover {
            Some(mover) => pos2(
                laid((bounds.left() - mover.corner.0) / mover.unit + mover.scrolled.0),
                laid((bounds.top() - mover.corner.1) / mover.unit + mover.scrolled.1),
            ),
            None => window.min,
        };
        Some(Rect::from_min_size(at, size))
    }

    /// The space `element` is laid out in.
    fn around(&mut self, element: &Element) -> Space {
        let holder = element.parent_element().and_then(|above| {
            let holders = format!("[{MOVES}], [{SCALES}], .beui-overlay");
            above.closest(&holders).ok().flatten()
        });
        holder.map_or(PAGE, |holder| self.inside(&holder))
    }

    fn inside(&mut self, holder: &Element) -> Space {
        if let Some(known) = self.known.get(holder).as_f64() {
            return self.spaces[known as usize];
        }
        let overlay = holder.matches(".beui-overlay").unwrap_or(false);
        let around = match overlay {
            true => PAGE,
            false => self.around(holder),
        };
        let space = match (holder.has_attribute(MOVES), holder.has_attribute(SCALES)) {
            (true, _) => {
                let zoom = canvas_scale(holder);
                let bounds = holder.get_bounding_client_rect();
                Space {
                    zoom,
                    mover: Some(Mover {
                        corner: (bounds.left(), bounds.top()),
                        scrolled: (number(holder, "scrollLeft"), number(holder, "scrollTop")),
                        unit: around.shown * zoom,
                    }),
                    ..around
                }
            }
            (false, true) => Space {
                shown: around.shown * around.zoom,
                ..around
            },
            (false, false) => around,
        };
        self.known
            .set(holder, &JsValue::from(self.spaces.len() as u32));
        self.spaces.push(space);
        space
    }
}

/// How much larger `mover` shows what it holds, when it is a canvas's.
fn canvas_scale(mover: &Element) -> f64 {
    let scale = mover.dyn_ref::<HtmlElement>().and_then(|mover| {
        let scale = mover.style().get_property_value(crate::canvas::SCALE);
        scale.ok()?.trim().parse().ok()
    });
    scale.unwrap_or(1.0)
}

/// The size `element` is laid out at, being shown at `size` in a space shown `shown` times as
/// large. The page says it in whole pixels only, so the size shown, which it gives in full, is
/// taken unless something turns the element.
fn laid_size(element: &Element, size: (f64, f64), shown: f64) -> Vec2 {
    let (width, height) = (size.0 / shown, size.1 / shown);
    let whole = element
        .dyn_ref::<HtmlElement>()
        .map(|element| (element.offset_width(), element.offset_height()));
    match whole {
        Some((whole_width, whole_height))
            if (width - f64::from(whole_width)).abs() > 1.0
                || (height - f64::from(whole_height)).abs() > 1.0 =>
        {
            vec2(whole_width as f32, whole_height as f32)
        }
        _ => vec2(laid(width), laid(height)),
    }
}

/// `length` as browsers lay it out, in 64ths of a pixel, so that one worked out from where it is
/// shown is the same wherever that is.
fn laid(length: f64) -> f32 {
    ((length * 64.0).round() / 64.0) as f32
}

fn number(element: &Element, property: &str) -> f64 {
    let value = js_sys::Reflect::get(element, &property.into()).ok();
    value.and_then(|value| value.as_f64()).unwrap_or(0.0)
}
