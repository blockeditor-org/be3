use super::*;
use beui_types::{Extent, Sides};
use beui_view::primitives::*;
use beui_view::reactive::*;
use std::cell::Cell;
use std::rc::Rc;

/// Frames that repaint only what lies beside a translucent group draw no layer, but the next that
/// repaints the group does, into those it had.
#[test]
fn a_fade_that_lasts_keeps_its_layers_through_frames_beside_it() {
    let drawing = beui_draw::drawing(Green::default());
    let held = Rc::new(Cell::new(None));
    let mut document = build({
        let held = held.clone();
        move || {
            let beside = create_signal(Color32::WHITE);
            let within = create_signal(Color32::WHITE);
            held.set(Some((beside, within)));
            view! {
                <Root clear_color={Color32::BLACK}>
                    <List spacing=0.0>
                        <Frame
                            fill={beside}
                            width={Extent::px(16.0)}
                            height={Extent::px(16.0)}
                        />
                        <Frame opacity=0.5 padding={Sides::new(16.0, 16.0, 0.0, 0.0)}>
                            <Frame
                                fill={within}
                                padding={Sides::all(8.0)}
                                height={Extent::px(24.0)}
                            >
                                <Drawing draw={Prop::Static(draw_gpu(Some(drawing.clone())))} />
                            </Frame>
                        </Frame>
                    </List>
                </Root>
            }
        }
    });
    let (beside, within) = held.get().expect("the view is built");
    let context = Context::new(beui_font_skrifa::SkrifaFonts::default());
    let mut target = Target::new();
    let mut layers = |whole: bool| {
        target.draw_in(
            &context,
            Color32::BLACK,
            |output| match whole {
                true => Repaint::Everything,
                false => output.repaint(Color32::BLACK),
            },
            |painter| document.show(painter.ctx(), everything()),
        );
        let renderer = &target.renderer;
        assert!(renderer.layered, "Vello keeps its layers");
        let groups = renderer.groups.as_ref().expect("the group is drawn apart");
        let layer = groups.layer_view(0).expect("the group's layer").clone();
        (layer, renderer.opacities.len())
    };
    let (layer, _) = layers(true);
    beside.set(Color32::from_rgb(255, 0, 0));
    let beside = layers(false);
    assert_eq!(beside.1, 0, "the frame beside the group draws none");
    assert!(beside.0 == layer, "the layer stays for the group");
    within.set(Color32::from_rgb(0, 0, 255));
    let within = layers(false);
    assert_eq!(within.1, 1, "the frame in the group draws it");
    assert!(within.0 == layer, "and draws it into the layer it had");
}
