use be_lib_glass_look::NAME;

use super::*;
use crate::WindowId;
use crate::primitives::Frame;
use crate::reactive::*;

/// Below its lowest stop the panel goes down as it is, and what it holds is cut where that ends.
#[test]
fn a_sheet_going_down_whole_is_filled_to_its_foot() {
    const HELD: Color32 = Color32::from_rgb(10, 200, 30);
    let _root = RootScope::new();
    let document = build_node(move || {
        view! {
            <styled::ModalSheet open=true detent=styled::Detent::Middle on_dismiss={|| ()}>
                <Frame height=1000.0 fill=HELD />
            </styled::ModalSheet>
        }
    });
    let mut harness = Harness::sized(document, vec2(400.0, 600.0));
    harness
        .context()
        .windows()
        .set_hosted_effect(WindowId::MAIN, Some(NAME));
    harness.settle();
    let mut finger = pos2(200.0, 400.0);
    harness.touch(TouchPhase::Start, finger);
    let mut lowered = 0;
    while finger.y < 590.0 {
        finger.y += 2.0;
        harness.touch(TouchPhase::Move, finger);
        let panes = panes_in(harness.document(), WindowId::MAIN);
        let [pane] = &panes[..] else {
            panic!("the sheet is one pane: {panes:?}");
        };
        let foot = pane.rect.bottom().min(600.0);
        lowered += usize::from(foot > 592.0);
        let shapes = harness.frame(Vec::new()).main().shapes();
        let held = shapes.iter().find_map(|shape| match shape {
            Shape::Rect {
                rect, color, clip, ..
            } if *color == HELD => Some(rect.intersect(*clip).bottom()),
            _ => None,
        });
        assert_eq!(held, Some(foot), "with the finger at {finger:?}");
    }
    assert!(lowered > 3, "it went below its lowest stop");
}
