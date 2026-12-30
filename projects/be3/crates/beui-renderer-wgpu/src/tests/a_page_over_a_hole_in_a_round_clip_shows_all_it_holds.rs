use super::*;
use beui_types::Corners;

const FACE: Color32 = Color32::from_rgb(0, 0, 255);
const HELD: Color32 = Color32::from_rgb(0, 255, 0);

/// A sheet whose foot fades or does not, with a page slid half over another in it: each page cuts
/// away what lies under it, and nothing past the sheet's round corners.
#[test]
fn a_page_over_a_hole_in_a_round_clip_shows_all_it_holds() {
    for fade in [0.0, 12.0] {
        let gap = Some(Effect {
            name: "ripples",
            part: EffectPart::Gap,
        });
        let mut document = build(move || {
            view! {
                <Root clear_color={Color32::TRANSPARENT}>
                    <Layers>
                        <Frame fill=Color32::WHITE />
                        <Frame clip=true radius=20.0 fade_edges={Sides::ZERO.bottom(fade)}>
                            <Frame
                                fill=FACE
                                effect={gap.clone()}
                                radius={Corners::new(20.0, 20.0, 0.0, 0.0)}
                                clip=true
                            >
                                <Layers>
                                    <Frame fill=FACE />
                                    <Frame translate={vec2(32.0, 0.0)}>
                                        <Frame fill=FACE effect={gap.clone()}>
                                            <Frame padding={Sides::all(8.0)}>
                                                <Frame width=16.0 height=16.0 fill=HELD />
                                            </Frame>
                                        </Frame>
                                    </Frame>
                                </Layers>
                            </Frame>
                        </Frame>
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
        assert_eq!(drawn.pixel(1, 1), [255; 4], "{fade}: cut by its corner");
        assert_eq!(drawn.pixel(16, 30), [0, 0, 255, 255], "{fade}: beneath");
        assert_eq!(drawn.pixel(44, 40), [0; 4], "{fade}: the page's hole");
        assert_eq!(drawn.pixel(48, 16), [0, 255, 0, 255], "{fade}: on the page");
    }
}
