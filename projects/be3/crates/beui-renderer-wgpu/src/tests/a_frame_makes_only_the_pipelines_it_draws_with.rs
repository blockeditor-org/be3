use super::*;
use beui_view::primitives::*;

/// Vello has six pipelines that take a driver tens of milliseconds each, and most frames draw
/// with one of them: a first frame waits for that one, and for three that clear and copy.
#[test]
fn a_frame_makes_only_the_pipelines_it_draws_with() {
    let instance = wgpu::Instance::default();
    let pipelines = || {
        let report = instance
            .generate_report()
            .expect("a native instance reports");
        report.hub.render_pipelines.num_allocated
    };
    let context = Context::new(beui_font_skrifa::SkrifaFonts::default());
    let mut target = Target::of(&instance, FORMAT);
    let mut made = |opacity: f32| {
        let mut document = build(|| {
            view! {
                <Root clear_color={Color32::BLACK}>
                    <Frame opacity>
                        <Frame fill=Color32::WHITE padding={Sides::new(16.0, 16.0, 0.0, 0.0)}>
                            <Frame fill={Color32::from_rgb(255, 0, 0)} />
                        </Frame>
                    </Frame>
                </Root>
            }
        });
        let before = pipelines();
        target.draw_in(
            &context,
            Color32::BLACK,
            |_| Repaint::Everything,
            |painter| document.show(painter.ctx(), everything()),
        );
        pipelines() - before
    };
    assert_eq!(made(1.0), 4);
    assert_eq!(made(0.5), 1, "the one that draws a layer's strips");
    assert_eq!(made(0.5), 0);
}
