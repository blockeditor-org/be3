use beui_core::program::accessibility_dump::AccessibilityDump;

use super::*;
use crate::primitives::Overlay;
use crate::primitives::*;
use crate::reactive::*;
use beui::layer::{OverlayAnchor, Placement};

#[test]
fn an_escaped_overlay_is_described_where_it_is_shown_as_what_holds_its_opener_moves() {
    let _root = crate::reactive::RootScope::new();
    let above = create_signal(60.0_f32);
    let document = build_node(move || {
        view! {
            <List spacing=0.0>
                <Frame height=above />
                <Frame @test_id="page" height=80.0>
                    <Frame @test_id="opener" width=50.0 height=20.0>
                        <Overlay
                            anchor=OverlayAnchor::Point(pos2(40.0, 70.0))
                            placement=Placement::BELOW_START
                            open=true
                        >
                            <Frame @test_id="escaped" width=40.0 height=30.0 />
                        </Overlay>
                    </Frame>
                </Frame>
            </List>
        }
    });
    let mut harness = Harness::new(document);
    harness
        .context()
        .windows()
        .set_layer_space(WindowId::MAIN, Some(LAYER_SPACE));
    let mut dump = AccessibilityDump::new();
    for height in [60.0, 60.0, 20.0, 20.0] {
        above.set(height);
        dump.update(
            harness
                .frame(Vec::new())
                .accessibility_tree("Test", VIEWPORT),
        );
    }
    let escaped = harness.find("escaped");
    assert_eq!(
        dump.rendered().test_ids().rect("escaped"),
        Some(harness.rect(escaped)),
        "it stays where it is shown as the page its opener is in moves:\n{}",
        dump.rendered().text()
    );
}
