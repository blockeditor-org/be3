use super::*;
use beui_view::primitives::*;
use beui_view::reactive::{test_id, view};

/// Its surface lies beneath the fade and again under what the fade holds, whose own fills reach that
/// surface's edges and no further, and scroll by themselves.
#[test]
fn a_sheets_fade_into_its_own_surface_takes_no_layer() {
    const SURFACE: Color32 = Color32::from_rgb(20, 40, 90);
    const OTHER: Color32 = Color32::from_rgb(90, 40, 20);
    let taken = |panel: Color32| {
        let mut document = build(|| {
            view! {
                <Root clear_color={Color32::BLACK}>
                    <Frame padding={Sides::ZERO.top(40.0)}>
                        <Frame fill=SURFACE>
                            <Frame fade_edges={Sides::ZERO.bottom(30.0)}>
                                <Frame fill={panel}>
                                    <PlainScroll @test_id="scroll">
                                        <Frame height=90.0 fill={Color32::from_rgb(200, 90, 10)}>
                                            <Frame fill={Color32::from_rgb(220, 90, 10)} />
                                        </Frame>
                                    </PlainScroll>
                                </Frame>
                            </Frame>
                        </Frame>
                    </Frame>
                </Root>
            }
        });
        let scroll = document.find_test_id("scroll").unwrap();
        document.set_scroll_offset(scroll, 10.0);
        let context = Context::new(beui_font_skrifa::SkrifaFonts::default());
        let mut target = Target::in_format(wgpu::TextureFormat::Rgba8Unorm);
        layers(|| {
            target.draw_in(
                &context,
                Color32::BLACK,
                |_| Repaint::Everything,
                |painter| document.show(painter.ctx(), everything()),
            );
        })
    };
    assert_eq!(taken(SURFACE), 0);
    assert!(taken(OTHER) > 0, "another colour isn't faded into");
}
