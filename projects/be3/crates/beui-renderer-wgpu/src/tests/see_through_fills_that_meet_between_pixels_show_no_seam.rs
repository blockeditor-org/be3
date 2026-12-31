use super::picture::*;
use super::*;
use beui_view::reactive::{Draw, Painter};

/// Two fills of a see-through group that meet between two pixels at a phone's scale end on the same
/// whole one, so that neither shows through the other there.
#[test]
fn see_through_fills_that_meet_between_pixels_show_no_seam() {
    let draw: Draw = Rc::new(move |painter: &Painter, _: Rect| {
        for (from, to) in [(2.0, 5.0), (5.0, 9.0), (9.0, 14.0)] {
            let fill = Rect::from_min_max(pos2(from, 2.0), pos2(to, 14.0));
            painter.rect_filled(fill, 0.0, Color32::WHITE);
        }
    });
    let mut document = build(move || {
        view! {
            <Root clear_color={Color32::BLACK}>
                <Frame opacity=0.5>
                    <Drawing draw={draw.clone()} />
                </Frame>
            </Root>
        }
    });
    let context = Context::new(beui_font_skrifa::SkrifaFonts::default());
    context.set_pixels_per_point(SCALE);
    let mut picture = Picture::new();
    picture.background = Color32::BLACK;
    let screen = Rect::from_min_size(Pos2::ZERO, vec2(PIXELS.0 as f32, PIXELS.1 as f32) / SCALE);
    let output = context.run(|context| document.show(context, screen));
    let taken = layers(|| {
        picture.draw(output.main());
    });
    assert_eq!(taken, 0);
    let [shown, _] = picture.read();
    // From 2 points to 14, on row 20.
    for x in 5..37 {
        let red = shown[(20 * PIXELS.0 as usize + x) * 4];
        assert!(red.abs_diff(128) <= 1, "at {x}: {red}");
    }
}
