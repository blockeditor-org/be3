use super::*;
use beui::reactive::view;
use beui::vec2;
use beui::{TouchId, TouchPhase};

#[test]
fn a_long_sheet_fades_its_content_and_bounces_as_a_panel() {
    let document = build(move || {
        view! {
            <Root>
                <ModalSheet open=true detent=Detent::Middle on_dismiss={|| ()}>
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
    let touch = |test: &mut DocumentTest, phase, pos| {
        test.frame(vec![Input::Touch {
            id: TouchId {
                device: 1,
                finger: 0,
            },
            phase,
            pos,
            force: None,
        }]);
    };
    test.settle();
    let from = test.rect_of("sheet.outside").center();
    touch(&mut test, TouchPhase::Start, from);
    touch(&mut test, TouchPhase::Move, from - vec2(0.0, 230.0));
    test.snapshot("half_open_sheet_expands_from_the_backdrop");
    touch(&mut test, TouchPhase::End, from - vec2(0.0, 230.0));
    test.settle();
    assert_eq!(test.rect_of("sheet.handle").top(), 60.0);
    test.snapshot("sheet_fades_at_the_start");
    test.scroll(pos2(200.0, 300.0), vec2(0.0, 300.0));
    test.settle();
    test.snapshot("sheet_fades_in_the_middle");
    let top = test.rect_of("sheet.handle").top();
    touch(&mut test, TouchPhase::Start, pos2(200.0, 200.0));
    touch(&mut test, TouchPhase::Move, pos2(200.0, 260.0));
    touch(&mut test, TouchPhase::Move, pos2(200.0, 320.0));
    touch(&mut test, TouchPhase::End, pos2(200.0, 320.0));
    let mut bounced = false;
    for _ in 0..120 {
        test.frame(Vec::new());
        if test.rect_of("sheet.handle").top() > top + 4.0 {
            bounced = true;
            test.snapshot("sheet_bounces_at_the_start");
            break;
        }
    }
    assert!(bounced);
    test.settle();
    // The bounce lowered it to a stop: a wheel raises it to its top first, then scrolls on.
    for _ in 0..2 {
        test.scroll(pos2(200.0, 300.0), vec2(0.0, 10000.0));
        test.settle();
    }
    test.snapshot("sheet_fades_at_the_end");
    // Pulled past its end, the whole of it goes up, its grip too.
    let from = pos2(200.0, 500.0);
    touch(&mut test, TouchPhase::Start, from);
    touch(&mut test, TouchPhase::Move, from - vec2(0.0, 60.0));
    touch(&mut test, TouchPhase::Move, from - vec2(0.0, 100.0));
    assert!(test.rect_of("sheet.handle").top() < 50.0);
    test.snapshot("a_scrolled_sheet_pulled_past_its_end");
    touch(&mut test, TouchPhase::Cancel, from - vec2(0.0, 100.0));
    test.settle();
    let from = test.rect_of("sheet.handle").center();
    touch(&mut test, TouchPhase::Start, from);
    touch(&mut test, TouchPhase::Move, from + vec2(0.0, 160.0));
    test.snapshot("scrolled_sheet_dragged_by_the_handle");
    touch(&mut test, TouchPhase::End, from + vec2(0.0, 160.0));
    test.settle();
    // Raised to its top again, it scrolls what it holds on from where it shows: a pull down
    // scrolls that back rather than lowering the sheet.
    for _ in 0..3 {
        test.scroll(pos2(200.0, 500.0), vec2(0.0, 1.0));
        test.settle();
    }
    assert_eq!(test.rect_of("sheet.handle").top(), 60.0);
    touch(&mut test, TouchPhase::Start, pos2(200.0, 300.0));
    touch(&mut test, TouchPhase::Move, pos2(200.0, 360.0));
    touch(&mut test, TouchPhase::Move, pos2(200.0, 420.0));
    assert_eq!(
        test.rect_of("sheet.handle").top(),
        60.0,
        "what it holds scrolls back under the grip"
    );
    touch(&mut test, TouchPhase::Cancel, pos2(200.0, 420.0));
    test.settle();
    // Lowered again for the drag from above.
    let from = test.rect_of("sheet.handle").center();
    touch(&mut test, TouchPhase::Start, from);
    touch(&mut test, TouchPhase::Move, from + vec2(0.0, 160.0));
    touch(&mut test, TouchPhase::End, from + vec2(0.0, 160.0));
    test.settle();
    let from = test.rect_of("sheet.outside").center();
    touch(&mut test, TouchPhase::Start, from);
    touch(&mut test, TouchPhase::Move, from + vec2(0.0, 120.0));
    test.snapshot("sheet_dragged_from_above");
    touch(&mut test, TouchPhase::Cancel, from + vec2(0.0, 120.0));
}
