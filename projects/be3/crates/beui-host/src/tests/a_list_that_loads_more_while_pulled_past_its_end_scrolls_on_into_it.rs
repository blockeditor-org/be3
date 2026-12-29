use super::*;
use crate::primitives::*;
use crate::reactive::*;

/// The pull is taken back into the finger's next move, by the list itself or by the sheet that
/// showed it.
#[test]
fn a_list_that_loads_more_while_pulled_past_its_end_scrolls_on_into_it() {
    let _root = crate::reactive::RootScope::new();
    let rows = create_signal(SHEET_ROWS);
    let alone = build_node(move || {
        view! {
            <List spacing=0.0>
                <ListItem grow=1.0>
                    <styled::Scroll @test_id="list">
                        <Frame @test_id="first" />
                        <ForEach value={move || indices(rows.get())}>|_: usize|
                            <Frame height=SHEET_ROW_HEIGHT />
                        </ForEach>
                    </styled::Scroll>
                </ListItem>
            </List>
        }
    });
    let mut harness = Harness::sized(alone, Vec2::new(400.0, 600.0));
    harness.settle();
    let list = harness.find("list");
    goes_on(&mut harness, rows, &|harness| banded(harness, list));

    let rows = create_signal(SHEET_ROWS);
    let sheet = NodeRef::new();
    let closed = create_signal(0);
    let document = sheet_around_a_list(styled::Detent::High, sheet, closed, rows);
    let mut harness = Harness::sized(document, Vec2::new(400.0, 600.0));
    harness.settle();
    let handle = harness.find("sheet.handle");
    let rested = harness.rect(handle).top();
    goes_on(&mut harness, rows, &|harness| {
        rested - harness.rect(handle).top()
    });
}

fn goes_on(harness: &mut Harness, rows: Signal<usize>, pulled: &dyn Fn(&Harness) -> f32) {
    let list = harness.find("list");
    let mut at = pos2(200.0, 500.0);
    harness.touch(TouchPhase::Start, at);
    for _ in 0..60 {
        at.y -= 20.0;
        harness.touch(TouchPhase::Move, at);
    }
    let end = harness.document().scroll_offset(list);
    let past = pulled(harness);
    assert!(past > 10.0, "past its end, by {past}");

    rows.set(SHEET_ROWS * 3);
    harness.frame(Vec::new());
    at.y -= 20.0;
    harness.touch(TouchPhase::Move, at);
    let past = pulled(harness);
    assert!(past.abs() < 0.1, "still pulled, by {past}");
    let on = harness.document().scroll_offset(list);
    assert!(
        on > end + 20.0,
        "it goes on by what was pulled, to {on} from {end}"
    );
    harness.touch(TouchPhase::End, at);
    harness.settle();
}
