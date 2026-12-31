use super::*;
use beui_types::{Direction, Extent, Sides};

/// A disabled row of a menu, a mark beside a label, shows what it does on a layer. One with
/// something behind its label needs the layer.
#[test]
fn a_see_through_row_whose_shapes_lie_apart_takes_no_layer() {
    let shown = |behind: Color32| {
        let mut document = build(move || {
            let mark = Color32::from_rgb(200, 90, 10);
            view! {
                <Root clear_color={Color32::from_rgb(20, 40, 90)}>
                    <Frame opacity=0.5>
                        <Frame opacity=0.8>
                            <Frame fill={behind} padding={Sides::all(8.0)}>
                                <List direction=Direction::Horizontal spacing=8.0>
                                    <Frame
                                        fill={mark}
                                        width={Extent::px(8.0)}
                                        height={Extent::px(8.0)}
                                    />
                                    <Text color=Color32::WHITE>{"Vary"}</Text>
                                </List>
                            </Frame>
                        </Frame>
                    </Frame>
                </Root>
            }
        });
        let context = Context::new(beui_font_skrifa::SkrifaFonts::default());
        let mut target = Target::in_format(wgpu::TextureFormat::Rgba8Unorm);
        let ground = Color32::from_rgb(20, 40, 90);
        let mut painting = None;
        let taken = layers(|| {
            let output = target.draw_in(
                &context,
                ground,
                |_| Repaint::Everything,
                |painter| document.show(painter.ctx(), everything()),
            );
            painting = Some(beui_core::painting::painting(
                output.main(),
                vec2(SIZE as f32, SIZE as f32),
                1.0,
                ground,
                beui_core::painting::Punches::Shown,
            ));
        });
        let painting = painting.expect("it is drawn").expect("the frame paints");
        let expected = beui_paint_raster::rasterize(&painting.frame, [20, 40, 90, 255], |key| {
            painting.textures.get(&key)
        })
        .expect("the painting rasterizes");
        let drawn = target.read();
        for (at, want) in expected.rgba.iter().enumerate() {
            let (x, y) = (at as u32 % SIZE, at as u32 / SIZE);
            let got = drawn.pixel(x, y);
            let off = want.iter().zip(got).map(|(want, got)| want.abs_diff(got));
            assert!(
                off.max() <= Some(4),
                "at ({x}, {y}) it is {got:?} where the painting has {want:?}"
            );
        }
        taken
    };
    assert_eq!(shown(Color32::TRANSPARENT), 0);
    assert!(shown(Color32::from_rgb(40, 60, 120)) > 0);
}
