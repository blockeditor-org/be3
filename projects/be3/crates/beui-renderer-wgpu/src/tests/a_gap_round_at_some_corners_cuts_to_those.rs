use super::*;
use beui_types::Corners;

const FACE: Color32 = Color32::from_rgb(0, 0, 255);

/// The cover of a sheet that is round only at its top.
#[test]
fn a_gap_round_at_some_corners_cuts_to_those() {
    let gap = Some(Effect {
        name: "ripples",
        part: EffectPart::Gap,
    });
    let mut document = build(move || {
        view! {
            <Root clear_color={Color32::TRANSPARENT}>
                <Layers>
                    <Frame fill=Color32::WHITE />
                    <Frame
                        fill=FACE
                        effect={gap.clone()}
                        radius={Corners::new(20.0, 20.0, 0.0, 0.0)}
                    />
                </Layers>
            </Root>
        }
    });
    let context = Context::new(beui_font_skrifa::SkrifaFonts::default());
    context
        .windows()
        .set_hosted_effect(WindowId::MAIN, Some("ripples"));
    let mut target = Target::in_format(wgpu::TextureFormat::Rgba8Unorm);
    target.draw_in(
        &context,
        Color32::TRANSPARENT,
        |_| Repaint::Everything,
        |painter| document.show(painter.ctx(), everything()),
    );
    let drawn = target.read();
    assert_eq!([drawn.pixel(1, 1), drawn.pixel(62, 1)], [[255; 4]; 2]);
    assert_eq!([drawn.pixel(1, 62), drawn.pixel(32, 32)], [[0; 4]; 2]);
}
