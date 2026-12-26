use super::*;
use beui_view::primitives::*;
use beui_view::reactive::view;

/// As a sheet's grip is, which reaches its surface's edges and no further.
#[test]
fn a_fade_holding_a_fill_as_wide_as_the_colour_it_fades_into_takes_no_layer() {
    let mut document = build(|| {
        view! {
            <Root clear_color={Color32::BLACK}>
                <Frame padding={Sides::ZERO.top(40.0)}>
                    <Frame fill={Color32::from_rgb(20, 40, 90)}>
                        <Frame fade_edges={Sides::ZERO.bottom(30.0)}>
                            <Frame fill={Color32::from_rgb(200, 90, 10)} />
                        </Frame>
                    </Frame>
                </Frame>
            </Root>
        }
    });
    let context = Context::new(beui_font_skrifa::SkrifaFonts::default());
    let mut target = Target::in_format(wgpu::TextureFormat::Rgba8Unorm);
    let taken = layers(|| {
        target.draw_in(
            &context,
            Color32::BLACK,
            |_| Repaint::Everything,
            |painter| document.show(painter.ctx(), everything()),
        );
    });
    assert_eq!(taken, 0);
}
