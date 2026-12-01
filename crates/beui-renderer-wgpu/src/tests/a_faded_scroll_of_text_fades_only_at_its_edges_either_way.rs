use super::*;
use beui_components_unstyled::Scroll;
use beui_types::Sides;
use beui_view::primitives::*;
use beui_view::reactive::*;
use beui_view::types::Direction;

/// A scroll of labelled rows, as a tab bar (across) or a text (down) is: each glyph lays its
/// texels through the paint's transform, and the scroll's fade, drawn after them, still ramps
/// only at its own edges. At rest the far edge fades; scrolled a little, both do and the rows
/// between them show whole.
#[test]
fn a_faded_scroll_of_text_fades_only_at_its_edges_either_way() {
    for direction in [Direction::Horizontal, Direction::Vertical] {
        let mut document = build(move || {
            view! {
                <Root clear_color={Color32::BLACK}>
                    <Scroll @test_id="scroll" direction style={plain_scroll().fading(16.0)}>
                        <ForEach value={(0..4).collect::<Vec<usize>>()}>|_: usize|
                            <Frame
                                width=32.0
                                height=32.0
                                radius=0.0
                                fill=Color32::WHITE
                                padding={Sides::new(20.0, 20.0, 0.0, 0.0)}
                            >
                                <Text color={Color32::BLACK}>"ab"</Text>
                            </Frame>
                        </ForEach>
                    </Scroll>
                </Root>
            }
        });
        let scroll = document
            .find_test_id("scroll")
            .expect("the scroll is built");
        let context = Context::new(beui_font_skrifa::SkrifaFonts::default());
        let everything = everything();
        // Along the scroll at 1, 32 and 62, across it at 4, where no glyph lies.
        let shown = |document: &mut Document| {
            let mut target = Target::new();
            target.draw_in(
                &context,
                Color32::BLACK,
                |_| Repaint::Everything,
                |painter| document.show(painter.ctx(), everything),
            );
            let capture = target.read();
            [1, 32, 62].map(|along| match direction {
                Direction::Horizontal => capture.pixel(along, 4)[0],
                Direction::Vertical => capture.pixel(4, along)[0],
            })
        };

        let [start, middle, end] = shown(&mut document);
        assert_eq!(start, 255, "{direction:?}: nothing lies before the start");
        assert_eq!(middle, 255, "{direction:?}: the rows show at rest");
        assert!(
            end < 128,
            "{direction:?}: more lies past the end, so it fades: {end}"
        );

        document.set_scroll_offset(scroll, 4.0);
        let [start, middle, end] = shown(&mut document);
        assert!(
            start < 128,
            "{direction:?}: scrolled, the start fades: {start}"
        );
        assert_eq!(middle, 255, "{direction:?}: scrolled, the rows still show");
        assert!(end < 128, "{direction:?}: {end}");
    }
}
