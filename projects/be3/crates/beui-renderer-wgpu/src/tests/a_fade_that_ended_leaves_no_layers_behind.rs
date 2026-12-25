use super::*;
use beui_types::Sides;
use beui_view::primitives::*;
use beui_view::reactive::*;
use std::cell::Cell;
use std::rc::Rc;

/// A layer is as large as the window, and what is drawn as a fade ends may stand for hours.
#[test]
fn a_fade_that_ended_leaves_no_layers_behind() {
    let held = Rc::new(Cell::new(None));
    let mut document = build({
        let held = held.clone();
        move || {
            let opacity = create_signal(1.0_f32);
            held.set(Some(opacity));
            view! {
                <Root clear_color={Color32::BLACK}>
                    <Frame opacity={opacity}>
                        <Frame fill=Color32::WHITE padding={Sides::new(16.0, 16.0, 0.0, 0.0)}>
                            <Frame fill={Color32::from_rgb(255, 0, 0)} />
                        </Frame>
                    </Frame>
                </Root>
            }
        }
    });
    let opacity = held.get().expect("the view is built");
    let context = Context::new(beui_font_skrifa::SkrifaFonts::default());
    let instance = wgpu::Instance::default();
    let mut target = Target::of(&instance, FORMAT);
    let mut textures = |shown: f32| {
        opacity.set(shown);
        target.draw_in(
            &context,
            Color32::BLACK,
            |_| Repaint::Everything,
            |painter| document.show(painter.ctx(), everything()),
        );
        let _ = target.read();
        let report = instance
            .generate_report()
            .expect("a native instance reports");
        report.hub.textures.num_allocated
    };
    let plain = textures(1.0);
    assert!(textures(0.5) > plain, "a fade is drawn in a layer");
    assert_eq!(textures(1.0), plain);
}
