use super::*;
use beui_components_unstyled::Scroll;
use beui_view::primitives::*;
use beui_view::reactive::*;

const SHADES: [Color32; 3] = [
    Color32::from_rgb(200, 40, 0),
    Color32::from_rgb(0, 160, 60),
    Color32::from_rgb(30, 60, 220),
];

fn scrolling() -> Document {
    build(|| {
        view! {
            <Root clear_color={beui_types::color::Color32::BLACK}>
                <Frame fill={Color32::from_rgb(20, 20, 20)} radius=0.0>
                    <List spacing=0.0>
                        <Frame height=12.0 fill=Color32::WHITE radius=0.0 />
                        <Frame height=40.0 fill={Color32::from_rgb(20, 20, 20)} radius=0.0>
                            <Scroll @test_id="scroll" style={plain_scroll()}>
                                <ForEach value={(0..20).collect::<Vec<usize>>()}>|row: usize|
                                    <Frame height=10.0>
                                        <Frame
                                            width=30.0
                                            height=6.0
                                            radius=0.0
                                            fill={SHADES[row % SHADES.len()]}
                                        />
                                    </Frame>
                                </ForEach>
                            </Scroll>
                        </Frame>
                    </List>
                </Frame>
            </Root>
        }
    })
}

/// An overlay drawn over the scroll from outside its document (as the inspector's flashes
/// are), moving between frames and saying where it was and is.
fn overlay(painter: &beui_core::painter::Painter, at: f32, was: Option<f32>) {
    let rect = |x: f32| Rect::from_min_size(pos2(x, 20.0), vec2(9.0, 22.0));
    painter.rect_filled(rect(at), 0.0, Color32::from_rgb(250, 250, 120));
    painter.ctx().report_damage(rect(at));
    if let Some(was) = was {
        painter.ctx().report_damage(rect(was));
    }
}

/// A scroll with another layer painted over it is still copied, and what that layer paints
/// over it is painted again where it is and where the copy carried it: each frame shows what
/// painting it all shows.
#[test]
fn copying_a_scroll_under_an_overlay_paints_what_a_full_repaint_would() {
    beui_core::paint_tools::install_paint_tools(Some(std::rc::Rc::new(
        beui_devtools::PaintVerifier::new(),
    )));
    let mut document = scrolling();
    let scroll = document
        .find_test_id("scroll")
        .expect("the scroll is built");
    let context = Context::new(beui_font_skrifa::SkrifaFonts::default());
    let mut target = Target::new();
    let everything = everything();
    target.draw_moving(&context, Color32::BLACK, |painter| {
        document.show(painter.ctx(), everything);
        overlay(painter, 10.0, None);
    });
    let mut moves = 0;
    let mut was = 10.0;
    for (offset, at) in [(3.0, 10.0), (6.0, 10.0), (9.0, 13.0)] {
        document.set_scroll_offset(scroll, offset);
        let moved = target.draw_moving(&context, Color32::BLACK, |painter| {
            document.show(painter.ctx(), everything);
            overlay(painter, at, Some(was));
        });
        was = at;
        moves += usize::from(moved.is_some());
        // Only the rows the scroll exposed and the overlay where it is and where the copy
        // carried it are painted: less than the scroll, so the copy did the rest.
        let scroll_area = 40.0 * SIZE as f32;
        let painted: f32 = target
            .damage
            .rects()
            .iter()
            .map(|rect| rect.width() * rect.height())
            .sum();
        assert!(
            painted < scroll_area,
            "scrolled to {offset}, {painted} points of the {scroll_area} the scroll shows are \
             painted again: {:?}",
            target.damage.rects()
        );

        let mut fresh = scrolling();
        let fresh_scroll = fresh.find_test_id("scroll").expect("the scroll is built");
        let mut whole = Target::new();
        let fresh_context = Context::new(beui_font_skrifa::SkrifaFonts::default());
        whole.draw_moving(&fresh_context, Color32::BLACK, |painter| {
            fresh.show(painter.ctx(), everything);
        });
        fresh.set_scroll_offset(fresh_scroll, offset);
        whole.draw_in(
            &fresh_context,
            Color32::BLACK,
            |_| Repaint::Everything,
            |painter| {
                fresh.show(painter.ctx(), everything);
                overlay(painter, at, None);
            },
        );
        let (copied, painted) = (target.read(), whole.read());
        for y in 0..SIZE {
            for x in 0..SIZE {
                assert_eq!(
                    copied.pixel(x, y),
                    painted.pixel(x, y),
                    "scrolled to {offset} under the overlay at {at}, the copied frame differs \
                     from a full repaint at {x},{y}"
                );
            }
        }
    }
    assert_eq!(
        moves, 3,
        "each scroll copies what it already showed, overlay and all"
    );
}
