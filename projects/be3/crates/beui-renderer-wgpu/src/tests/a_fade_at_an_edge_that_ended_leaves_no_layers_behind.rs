use super::*;
use beui_types::{Extent, Sides};
use beui_view::primitives::*;
use beui_view::reactive::{Draw, Painter, create_signal, view};
use std::cell::Cell;
use std::rc::Rc;

/// What scrolls under an edge is drawn on a layer there, and a rounded hole over something on
/// another. A frame that paints only what is beside them keeps those, and the first that shows
/// neither lets them go.
#[test]
fn a_fade_at_an_edge_that_ended_leaves_no_layers_behind() {
    for hole in [false, true] {
        let held = Rc::new(Cell::new(None));
        let mut document = build({
            let held = held.clone();
            move || {
                let beside = create_signal(Color32::WHITE);
                let shown = create_signal(false);
                held.set(Some((beside, shown)));
                let draw: Draw = Rc::new(move |painter: &Painter, rect: Rect| {
                    for inset in [0.0, 4.0, 8.0] {
                        let shade = Color32::from_rgb(200, 90, 10 + inset as u8);
                        painter.rect_filled(rect.shrink(inset), inset, shade);
                    }
                });
                view! {
                    <Root clear_color={Color32::BLACK}>
                        <List spacing=8.0>
                            <Frame
                                fill={beside}
                                width={Extent::px(16.0)}
                                height={Extent::px(16.0)}
                            />
                            <Frame fill={Color32::from_rgb(20, 40, 90)} radius=3.0>
                                <Frame
                                    height={Extent::px(32.0)}
                                    fade_edges={move || Sides::ZERO.bottom(match shown.get() && !hole {
                                        true => 12.0,
                                        false => 0.0,
                                    })}
                                >
                                    <Drawing draw={draw.clone()} />
                                </Frame>
                            </Frame>
                        </List>
                    </Root>
                }
            }
        });
        let (beside, shown) = held.get().expect("the view is built");
        let context = Context::new(beui_font_skrifa::SkrifaFonts::default());
        let instance = wgpu::Instance::default();
        let mut target = Target::of(&instance, FORMAT);
        let mut textures = |whole: bool, holed: bool| {
            target.draw_in(
                &context,
                Color32::BLACK,
                |output| match whole {
                    true => Repaint::Everything,
                    false => output.repaint(Color32::BLACK),
                },
                |painter| {
                    document.show(painter.ctx(), everything());
                    if holed {
                        painter.punch(Rect::from_min_max(pos2(20.0, 30.0), pos2(40.0, 50.0)), 5.0);
                    }
                },
            );
            let _ = target.read();
            let report = instance
                .generate_report()
                .expect("a native instance reports");
            report.hub.textures.num_allocated
        };
        let plain = textures(true, false);
        for _ in 0..2 {
            shown.set(true);
            let layered = textures(false, hole);
            assert!(layered > plain, "a hole: {hole}");
            beside.set(Color32::from_rgb(255, 0, 0));
            assert_eq!(textures(false, hole), layered, "beside it, a hole: {hole}");
            shown.set(false);
            assert_eq!(textures(false, false), plain, "a hole: {hole}");
            beside.set(Color32::WHITE);
            textures(false, false);
        }
    }
}
