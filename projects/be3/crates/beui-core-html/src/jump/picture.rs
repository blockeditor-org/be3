//! A picture of what a scroll holds, as far as it shows: a copy of the elements in sight, with an empty
//! box of the same size in place of each that isn't.

use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Element, Node};

/// How far beyond what shows a picture reaches, so that one is good for a little way more.
pub(super) const BEYOND: f32 = 256.0;
/// The most elements looked at and copied for one picture. Where it takes more, a jump shows nothing:
/// what was asked for must not come later for it.
const MOST: u32 = 1500;
/// What names an element, which a copy is not; radio buttons of one name let go of one another.
const NAMES: [&str; 3] = ["id", "data-testid", "name"];

struct Camera {
    /// What of the window is copied: left, top, right and bottom.
    sight: [f64; 4],
    left: u32,
    /// The copies to be scrolled once they are in the page, as what they are of is.
    scrolled: Vec<(Element, i32, i32)>,
}

pub(super) struct Picture {
    /// The scroll's own element, holding the copy.
    pub element: web_sys::HtmlElement,
    scrolled: Vec<(Element, i32, i32)>,
    /// How long what it is of is, which the copy must be too.
    length: (i32, i32),
}

impl Picture {
    /// Of what `live` in `scroll` shows now. `None` where that is too much to copy.
    pub(super) fn of(scroll: &Element, live: &Element) -> Option<Self> {
        let element = scroll.clone_node_with_deep(false).ok()?;
        let element: web_sys::HtmlElement = element.dyn_into().ok()?;
        for name in NAMES.into_iter().chain(["tabindex", "role"]) {
            let _ = element.remove_attribute(name);
        }
        let shows = scroll.get_bounding_client_rect();
        let beyond = f64::from(BEYOND);
        let mut camera = Camera {
            sight: [
                shows.left() - beyond,
                shows.top() - beyond,
                shows.right() + beyond,
                shows.bottom() + beyond,
            ],
            left: MOST,
            scrolled: vec![(element.clone().into(), scroll.scroll_left(), scroll.scroll_top())],
        };
        let copied = camera.copy(live)?;
        let _ = copied.remove_attribute("data-beui-lent");
        let _ = element.append_child(&copied);
        Some(Self {
            element,
            scrolled: camera.scrolled,
            length: (live.scroll_width(), live.scroll_height()),
        })
    }

    /// Scrolls it and what it holds as what it is of was, once it is in the page; whether it came out
    /// as that is laid out.
    pub(super) fn settle(&self) -> bool {
        for (element, left, top) in &self.scrolled {
            element.set_scroll_left(*left);
            element.set_scroll_top(*top);
        }
        let held = self.element.first_element_child();
        held.is_some_and(|held| {
            let (wide, long) = (held.scroll_width(), held.scroll_height());
            (wide - self.length.0).abs() <= 1 && (long - self.length.1).abs() <= 1
        })
    }
}

impl Camera {
    fn spend(&mut self, elements: u32) -> Option<()> {
        self.left = self.left.checked_sub(elements)?;
        Some(())
    }

    /// `source`, with a copy of each of its children in sight.
    fn copy(&mut self, source: &Element) -> Option<Element> {
        let copied: Element = source.clone_node_with_deep(false).ok()?.dyn_into().ok()?;
        unnamed(&copied);
        let (left, top) = (source.scroll_left(), source.scroll_top());
        if left != 0 || top != 0 {
            self.scrolled.push((copied.clone(), left, top));
        }
        draw(source, &copied);
        let mut child = source.first_element_child();
        while let Some(held) = child {
            self.spend(1)?;
            let _ = copied.append_child(&self.child(&held)?);
            child = held.next_element_sibling();
        }
        Some(copied)
    }

    fn child(&mut self, source: &Element) -> Option<Node> {
        let rect = source.get_bounding_client_rect();
        let [left, top, right, bottom] = self.sight;
        // One without a box of its own holds others that have one.
        let boxless = rect.width() == 0.0 && rect.height() == 0.0;
        let seen = rect.left() < right
            && rect.right() > left
            && rect.top() < bottom
            && rect.bottom() > top;
        if !boxless && !seen {
            if let Some(shell) = shell(source) {
                return Some(shell.into());
            }
        } else if !whole(source) {
            return self.copy(source).map(Into::into);
        }
        let within = source.query_selector_all("*").map_or(0, |held| held.length());
        self.spend(within)?;
        let copied = source.clone_node_with_deep(true).ok()?;
        let root: &Element = copied.dyn_ref()?;
        unnamed(root);
        if within > 0
            && let Ok(named) = root.query_selector_all("[id], [data-testid], [name]")
        {
            for at in 0..named.length() {
                if let Some(named) = named.item(at).and_then(|named| named.dyn_into().ok()) {
                    unnamed(&named);
                }
            }
        }
        Some(copied)
    }
}

fn unnamed(copied: &Element) {
    for name in NAMES {
        let _ = copied.remove_attribute(name);
    }
}

/// Whether `source` is laid out by all it holds: text, a table, a drawing.
fn whole(source: &Element) -> bool {
    if matches!(source.tag_name().as_str(), "TABLE" | "svg" | "SELECT" | "TEXTAREA") {
        return true;
    }
    let mut child = source.first_child();
    while let Some(held) = child {
        if held.node_type() == Node::TEXT_NODE
            && held.node_value().is_some_and(|text| !text.trim().is_empty())
        {
            return true;
        }
        child = held.next_sibling();
    }
    false
}

/// An empty box as large as `source`, in its place; `None` for one in a line of text, whose place is
/// its text's.
fn shell(source: &Element) -> Option<Element> {
    let style = crate::dom::window()?.get_computed_style(source).ok()??;
    let value = |name: &str| style.get_property_value(name).unwrap_or_default();
    if value("display").starts_with("inline") {
        return None;
    }
    let copied: Element = source.clone_node_with_deep(false).ok()?.dyn_into().ok()?;
    unnamed(&copied);
    let own = copied.get_attribute("style").unwrap_or_default();
    // Its size as it is laid out, whatever it is turned or scaled by.
    let (width, height) = (value("width"), value("height"));
    let sizing = value("box-sizing");
    let sized = format!(
        "{own}; box-sizing: {sizing}; flex: none; width: {width}; height: {height}; \
         min-width: 0; min-height: 0; max-width: none; max-height: none; visibility: hidden;"
    );
    let _ = copied.set_attribute("style", &sized);
    Some(copied)
}

/// Draws what is drawn in a canvas in its copy.
fn draw(source: &Element, copied: &Element) {
    if let (Some(source), Some(copied)) = (
        source.dyn_ref::<web_sys::HtmlCanvasElement>(),
        copied.dyn_ref::<web_sys::HtmlCanvasElement>(),
    ) && let Ok(Some(context)) = copied.get_context("2d")
        && let Ok(context) = context.dyn_into::<web_sys::CanvasRenderingContext2d>()
    {
        let _: Result<(), JsValue> = context.draw_image_with_html_canvas_element(source, 0.0, 0.0);
    }
}
