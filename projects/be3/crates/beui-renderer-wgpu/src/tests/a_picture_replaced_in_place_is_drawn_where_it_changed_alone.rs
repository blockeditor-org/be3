use super::*;
use beui_types::Extent;
use beui_view::native_api::draw_texture;
use beui_view::primitives::*;
use beui_view::reactive::{create_signal, view};
use std::cell::Cell;
use std::rc::Rc;

/// By the damage of the frame that shows another picture there.
#[test]
fn a_picture_replaced_in_place_is_drawn_where_it_changed_alone() {
    let mut target = Target::new();
    let (red, blue) = ([255, 0, 0, 255], [0, 0, 255, 255]);
    let [first, second] = [red, blue].map(|color| shown(texture_of(&target, 2, &[color; 4])));
    let still = first.clone();
    let held = Rc::new(Cell::new(None));
    let mut document = build({
        let held = held.clone();
        move || {
            let picture = create_signal(first);
            held.set(Some(picture));
            view! {
                <Root clear_color={Color32::BLACK}>
                    <List spacing=8.0>
                        <Frame width={Extent::px(16.0)} height={Extent::px(16.0)}>
                            <Drawing draw={move || draw_texture(Some(picture.get()), 0.0)} />
                        </Frame>
                        <Frame width={Extent::px(16.0)} height={Extent::px(16.0)}>
                            <Drawing draw={Prop::Static(draw_texture(Some(still.clone()), 0.0))} />
                        </Frame>
                    </List>
                </Root>
            }
        }
    });
    let picture = held.get().expect("the view is built");
    let context = Context::new(beui_font_skrifa::SkrifaFonts::default());
    let mut damaged = None;
    for color in [red, blue] {
        if color == blue {
            picture.set(second.clone());
        }
        target.draw_in(
            &context,
            Color32::BLACK,
            |output| {
                damaged = output.damage();
                output.repaint(Color32::BLACK)
            },
            |painter| document.show(painter.ctx(), everything()),
        );
        let capture = target.read();
        assert_eq!(capture.pixel(8, 8), color);
        assert_eq!(capture.pixel(8, 32), red);
    }
    let place = Rect::from_min_size(Pos2::ZERO, vec2(16.0, 16.0));
    assert!(
        damaged.is_some_and(|damaged| place.expand(2.0).intersect(damaged) == damaged),
        "{damaged:?}"
    );
}
