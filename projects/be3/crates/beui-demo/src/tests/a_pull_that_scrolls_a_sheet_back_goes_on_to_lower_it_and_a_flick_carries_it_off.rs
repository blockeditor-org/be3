use super::*;
use beui::reactive::view;
use beui::{TouchPhase, vec2};

/// Recorded: a finger pulls what the sheet holds back to its start, and the sheet down from
/// there; let go in a flick, it slides off at the speed it had.
#[test]
fn a_pull_that_scrolls_a_sheet_back_goes_on_to_lower_it_and_a_flick_carries_it_off() {
    let document = build(move || {
        let open = create_signal(true);
        view! {
            <Root>
                <ModalSheet open detent=Detent::Full on_dismiss={move || open.set(false)}>
                    <List spacing=Space::None>
                        <ForEach value={(1..=60).collect::<Vec<usize>>()}>|row: usize|
                            <ActionRow label={format!("Row {row}")} />
                        </ForEach>
                    </List>
                </ModalSheet>
            </Root>
        }
    });
    let mut test = DocumentTest::new(document, vec2(400.0, 600.0));
    test.settle();
    test.scroll(pos2(200.0, 300.0), vec2(0.0, 60.0));
    test.settle();
    let top = test.rect_of("sheet.handle").top();
    let at = |step: usize| pos2(200.0, 200.0 + step as f32 * 30.0);
    test.fingers(TouchPhase::Start, &[(1, at(0))]);
    for step in 1..=5 {
        test.fingers(TouchPhase::Move, &[(1, at(step))]);
        test.record();
    }
    assert!(
        test.rect_of("sheet.handle").top() > top + 30.0,
        "scrolled back, it is lowered by the same pull"
    );
    test.fingers(TouchPhase::End, &[(1, at(5))]);
    for _ in 0..12 {
        test.frame(Vec::new());
        test.record();
    }
    test.settle();
    assert!(!test.shown("sheet.handle"), "and the flick closes it");
    test.snapshot("a_sheet_pulled_from_its_content_and_flicked_off");
}
