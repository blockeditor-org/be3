use super::*;
use std::cell::RefCell;
use std::rc::Rc;

struct Told(Rc<RefCell<Vec<Region>>>);

impl Draw for Told {
    fn prepare(
        &self,
        _device: &wgpu::Device,
        _queue: &wgpu::Queue,
        _encoder: &mut wgpu::CommandEncoder,
        at: DrawAt,
    ) {
        self.0.borrow_mut().push(at.damage);
    }

    fn paint(&self, _pass: &mut wgpu::RenderPass<'_>, _at: DrawAt) {}
}

#[test]
fn a_drawing_is_told_what_of_the_target_is_damaged() {
    let told = Rc::new(RefCell::new(Vec::new()));
    let drawing = beui_draw::drawing(Told(told.clone()));
    let corners = Region::from(Rect::from_min_size(pos2(2.0, 2.0), vec2(4.0, 4.0)))
        .union(Rect::from_min_size(pos2(50.0, 50.0), vec2(4.0, 4.0)).into());
    let context = Context::new(beui_font_skrifa::SkrifaFonts::default());
    let mut target = Target::new();
    for repaint in [
        Repaint::Everything,
        Repaint::Region {
            region: corners,
            background: Color32::BLACK,
        },
    ] {
        target.draw_in(
            &context,
            Color32::BLACK,
            |_| repaint,
            |painter| painter.drawing(everything(), &drawing),
        );
    }
    let told = told.borrow();
    assert_eq!(told[0].rects(), [everything()]);
    assert_eq!(told[1], corners);
}
