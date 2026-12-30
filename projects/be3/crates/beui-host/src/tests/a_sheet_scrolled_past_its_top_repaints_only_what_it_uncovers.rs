use super::*;
use crate::reactive::*;

const STEP: f32 = 10.0;

/// In its window, and as a layer its host shows, as an app's sheet is, solid and on glass.
#[test]
fn a_sheet_scrolled_past_its_top_repaints_only_what_it_uncovers() {
    for (escapes, effect) in [(false, None), (true, None), (true, Some("glass"))] {
        let _root = crate::reactive::RootScope::new();
        let sheet = NodeRef::new();
        let document = build_node(move || {
            view! {
                <styled::ModalSheet
                    @node_ref=&sheet
                    open=true
                    detent={styled::Detent::High}
                    on_dismiss={|| {}}
                >
                    <List spacing=0.0>
                        <ForEach value={indices(SHEET_ROWS * 2)}>|row: usize|
                            <Frame height=SHEET_ROW_HEIGHT>
                                <Text>{format!("row {row}")}</Text>
                            </Frame>
                        </ForEach>
                    </List>
                </styled::ModalSheet>
            }
        });
        let mut harness = Harness::sized(document, Vec2::new(400.0, 600.0));
        if escapes {
            let context = harness.context();
            context.windows().set_layer_space(
                WindowId::MAIN,
                Some(crate::LayerSpace {
                    effect,
                    ..LAYER_SPACE
                }),
            );
            harness.frame(Vec::new());
        }
        harness.settle();
        let sheet = sheet.get();
        harness.frame(vec![Input::PointerMoved(pos2(200.0, 400.0))]);
        for step in 0..30 {
            let scroll = vec![Input::Scroll(ScrollDelta::Pixels(vec2(0.0, -STEP)))];
            let frame = harness.frame(scroll);
            let output = match escapes {
                true => &frame.escaped[0].output,
                false => frame.main(),
            };
            let moved = output.moved().expect("what the sheet showed is copied");
            assert_eq!(moved.by, vec2(0.0, -STEP));
            let area = |rect: &Rect| rect.width() * rect.height();
            let painted: f32 = output.damage.rects().iter().map(area).sum();
            assert!(
                painted < area(&moved.to()) / 4.0,
                "escaped {escapes}, {effect:?}, step {step}: {painted} of {} are painted: {:?}",
                area(&moved.to()),
                output.damage.rects()
            );
        }
        assert!(harness.document().scroll_offset(sheet) > 700.0);
    }
}
