use super::*;
use beui::reactive::view;
use beui::{TouchPhase, vec2};

/// As a picker is on a phone: the field over its list and Cancel under it move with the sheet, as
/// what bounces is the sheet and not the list in it.
#[test]
fn a_list_in_a_sheet_pulled_past_its_end_takes_the_sheets_field_and_button_with_it() {
    let query = create_signal(String::new());
    let document = build(move || {
        view! {
            <Root>
                <ModalSheet open=true detent=Detent::High on_dismiss={|| ()}>
                    <beui::styled::Frame height=480.0 padding=Space::Md>
                        <List spacing=Space::Md>
                            <TextInput @test_id="search" label="Search" value={query} />
                            <ListItem grow=1.0>
                                <Scroll @test_id="list">
                                    <ForEach value={(1..=30).collect::<Vec<usize>>()}>|row: usize|
                                        <ActionRow label={format!("Row {row}")} />
                                    </ForEach>
                                </Scroll>
                            </ListItem>
                            <Button @test_id="cancel" label="Cancel" on_click={|| ()} />
                        </List>
                    </beui::styled::Frame>
                </ModalSheet>
            </Root>
        }
    });
    let mut test = DocumentTest::new(document, vec2(400.0, 600.0));
    test.settle();
    let tops = |test: &DocumentTest| {
        ["sheet.handle", "search", "list", "cancel"].map(|part| test.rect_of(part).top())
    };
    let rested = tops(&test);
    test.scroll(pos2(200.0, 350.0), vec2(0.0, 10000.0));
    test.settle();
    let from = pos2(200.0, 450.0);
    test.fingers(TouchPhase::Start, &[(1, from)]);
    for step in 1..=10 {
        test.fingers(
            TouchPhase::Move,
            &[(1, from - vec2(0.0, step as f32 * 20.0))],
        );
    }
    let pulled = tops(&test);
    let by = rested[0] - pulled[0];
    assert!(by > 20.0, "the sheet is pulled up, by {by}");
    for (pulled, rested) in pulled.iter().zip(rested) {
        assert!((rested - pulled - by).abs() < 0.1, "{pulled} from {rested}");
    }
    test.snapshot("a_sheet_bouncing_around_the_list_in_it");
}
