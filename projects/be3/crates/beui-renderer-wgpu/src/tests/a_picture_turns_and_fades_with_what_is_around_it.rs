use super::*;
use beui_view::native_api::draw_texture;
use beui_view::primitives::*;

/// In the one render of the whole frame.
#[test]
fn a_picture_turns_and_fades_with_what_is_around_it() {
    let mut target = Target::in_format(wgpu::TextureFormat::Rgba8Unorm);
    let picture = shown(texture_of(&target, 2, &[[255, 0, 0, 255]; 4]));
    let quarter = std::f32::consts::FRAC_PI_2;
    let mut document = build(move || {
        view! {
            <Root clear_color={Color32::WHITE}>
                <Frame
                    padding={beui_types::Sides { left: 12.0, right: 12.0, top: 28.0, bottom: 28.0 }}
                >
                    <Frame opacity=0.5 rotate={quarter}>
                        <Drawing
                            draw={Prop::Static(draw_texture(Some(picture.clone()), 0.0))}
                        />
                    </Frame>
                </Frame>
            </Root>
        }
    });
    let context = Context::new(beui_font_skrifa::SkrifaFonts::default());
    target.draw_in(
        &context,
        Color32::WHITE,
        |_| Repaint::Everything,
        |painter| document.show(painter.ctx(), everything()),
    );
    let rendered = target.renderer.vello.as_ref().map(|vello| vello.rendered);
    assert_eq!(rendered, Some(1));
    let capture = target.read();
    let [red, green, ..] = capture.pixel(32, 16);
    assert_eq!(red, 255);
    assert!(green.abs_diff(128) <= 1, "half of the white shows: {green}");
    assert_eq!(
        capture.pixel(16, 32),
        [255; 4],
        "nothing where it lay unturned"
    );
}
