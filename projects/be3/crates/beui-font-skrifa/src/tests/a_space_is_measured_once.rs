use super::*;
use beui_core::font::{FontBackend, Shaping};
use beui_text_layout::Galley;
use beui_types::FontFamily;
use std::rc::Rc;

struct Shared(Rc<RefCell<SkrifaFonts>>);

impl FontBackend for Shared {
    fn shape(
        &mut self,
        text: &str,
        family: FontFamily,
        pixel_size: u32,
        shape: Shaping,
        pixels_per_point: f32,
    ) -> Galley {
        let mut fonts = self.0.borrow_mut();
        fonts.shape(text, family, pixel_size, shape, pixels_per_point)
    }

    fn raster(&mut self, galley: &Galley, raster: f32) -> Galley {
        self.0.borrow_mut().raster(galley, raster)
    }

    fn generation(&self) -> u64 {
        self.0.borrow().generation()
    }
}

#[test]
fn a_space_is_measured_once() {
    let shared = Rc::new(RefCell::new(SkrifaFonts::default()));
    let mut fonts = Fonts::new(Shared(shared.clone()));
    let galley = fonts.layout(" ", font(), TextLayout::DEFAULT, 1.0);
    assert!(galley.glyphs().is_empty(), "a space draws nothing");
    let shared = shared.borrow();
    let blank: Vec<_> = shared.glyphs.values().map(Option::is_none).collect();
    assert_eq!(blank, [true], "that it draws nothing is kept");
}
