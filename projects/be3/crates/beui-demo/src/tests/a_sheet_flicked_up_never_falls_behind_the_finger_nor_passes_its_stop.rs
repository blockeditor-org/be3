use super::*;
use beui::reactive::view;
use beui::{TouchPhase, vec2};

const FINGER: f32 = 20.0;
const HEIGHT: f32 = 914.0;

/// Recorded in `Settle`'s own terms: let go at a flick, a sheet covers at least what the finger
/// did a frame until less than a third of the way is left, and lands on its stop from below.
#[test]
fn a_sheet_flicked_up_never_falls_behind_the_finger_nor_passes_its_stop() {
    let document = build(move || {
        view! {
            <Root>
                <ModalSheet open=true detent=Detent::Middle on_dismiss={|| {}}>
                    <List spacing=Space::None>
                        <ForEach value={(1..=60).collect::<Vec<usize>>()}>|row: usize|
                            <ActionRow label={format!("Row {row}")} />
                        </ForEach>
                    </List>
                </ModalSheet>
            </Root>
        }
    });
    let mut test = DocumentTest::new(document, vec2(411.0, HEIGHT));
    test.settle();
    let at = |step: usize| pos2(200.0, 600.0 - step as f32 * FINGER);
    test.fingers(TouchPhase::Start, &[(1, at(0))]);
    for step in 1..=8 {
        test.fingers(TouchPhase::Move, &[(1, at(step))]);
    }
    test.fingers(TouchPhase::End, &[(1, at(8))]);
    let raised = |test: &DocumentTest| HEIGHT - test.rect_of("sheet.handle").top();
    let released = raised(&test);
    let mut path = vec![released];
    for _ in 0..20 {
        test.frame(Vec::new());
        path.push(raised(&test));
    }
    let stop = (HEIGHT * Detent::High.share()).round();
    let near = stop - (stop - released) / 3.0;
    assert!(
        path.is_sorted() && path.last().is_some_and(|last| (stop - last).abs() <= 2.0),
        "it rises to its stop at {stop} within 20 frames and never past it: {path:?}"
    );
    for pair in path.windows(2).filter(|pair| pair[1] < near) {
        assert!(
            pair[1] - pair[0] >= FINGER * 0.95,
            "it falls behind the finger: {path:?}"
        );
    }
}
