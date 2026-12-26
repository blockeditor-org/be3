use super::*;

#[test]
fn arrow_keys_walk_the_status_bar_item_by_item() {
    let mut fixture = Fixture::new();
    fixture.settle();
    fixture.walk_to("desktop.status");

    fixture.test.key(Key::ArrowRight, Modifiers::NONE);
    fixture.settle();
    assert!(
        fixture.focused_on("desktop.clock"),
        "the arrow moves from the status button to the clock beside it, though both sit in a group of their own"
    );
    fixture.test.key(Key::ArrowLeft, Modifiers::NONE);
    fixture.settle();
    assert!(fixture.focused_on("desktop.status"), "and back again");
}
