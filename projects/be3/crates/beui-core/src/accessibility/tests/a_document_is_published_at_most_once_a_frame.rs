use super::*;
use crate::context::Context;
use crate::font::{FontBackend, Shaping};
use beui_text_layout::Galley;
use beui_types::FontFamily;

/// Fonts for a frame that shapes no text.
struct NoText;

impl FontBackend for NoText {
    fn shape(&mut self, _: &str, _: FontFamily, _: u32, _: Shaping, _: f32) -> Galley {
        unreachable!("the frame shapes no text")
    }
}

#[test]
#[cfg(debug_assertions)]
#[should_panic(expected = "document 3 is published twice in one frame")]
fn a_document_is_published_at_most_once_a_frame() {
    // A document is one fragment of the window's tree: once a frame, every frame, and a second
    // time in one frame fails, naming it.
    let context = Context::new(NoText);
    let fragment = || Fragment::new(Vec::new(), AccessNodeId(3 << DOCUMENT_SHIFT), None);
    for _ in 0..2 {
        context.run(|context| context.accessibility().publish(3, fragment()));
    }
    context.run(|context| {
        context.accessibility().publish(3, fragment());
        context.accessibility().publish(3, fragment());
    });
}
