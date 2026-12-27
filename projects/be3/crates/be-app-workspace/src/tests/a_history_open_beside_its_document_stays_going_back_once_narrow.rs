use super::*;

const HISTORY: &str = "Revision history";

#[test]
fn a_history_open_beside_its_document_stays_going_back_once_narrow() {
    let (mut fixture, block) = editor_sized(Some(WIDE));
    show(&mut fixture, block, None);
    fixture.show_history();
    fixture.test.settle();
    assert!(fixture.says(HISTORY));

    fixture.test.set_size(Vec2::new(390.0, 720.0));
    fixture.settle();
    fixture.test.settle();
    assert!(fixture.says(HISTORY), "it had the focus");
    fixture.test.click("dock.back");
    fixture.settle();
    fixture.test.settle();
    assert_eq!(fixture.shown(), vec![block]);

    fixture.test.set_size(WIDE);
    fixture.settle();
    fixture.test.settle();
    assert!(
        fixture.says(HISTORY),
        "back opened nothing, so it closed nothing"
    );
}
