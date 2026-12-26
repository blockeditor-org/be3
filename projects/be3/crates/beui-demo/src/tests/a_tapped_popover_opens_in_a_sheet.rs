use super::*;
use beui::{TouchId, TouchPhase};

const PHONE: Vec2 = Vec2::new(390.0, 844.0);
/// Frames the sheet has been leaving for when it is painted partway out.
const LEAVING_FRAMES: usize = 5;

fn tap(test: &mut DocumentTest, pos: Pos2) {
    for phase in [TouchPhase::Start, TouchPhase::End] {
        test.frame(vec![Input::Touch {
            id: TouchId {
                device: 1,
                finger: 1,
            },
            phase,
            pos,
            force: None,
        }]);
    }
    test.frame(Vec::new());
}

#[test]
fn a_tapped_popover_opens_in_a_sheet() {
    let mut test = alone(PHONE, Page::Overlays);
    reveal(&mut test, "demo.filters");
    let trigger = test.rect_of("demo.filters").left_top() + Vec2::new(24.0, 12.0);
    test.click(trigger);
    test.settle();
    assert!(
        !test.shown("sheet.handle"),
        "a click opens the popover under its button"
    );
    press_key(&mut test, beui::Key::Escape);
    test.settle();
    tap(&mut test, trigger);
    test.settle();
    assert!(
        test.shown("sheet.handle"),
        "a tap opens the popover in a sheet"
    );
    test.snapshot("a_popover_in_a_sheet");

    press_key(&mut test, beui::Key::Escape);
    for _ in 0..LEAVING_FRAMES {
        test.frame(Vec::new());
    }
    test.snapshot("a_popovers_sheet_partway_out");
}
