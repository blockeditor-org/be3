use be_sdk_beui::BlockParent;
use be_sdk_beui::beui::{Key, Modifiers};

use super::*;

#[test]
fn escape_closes_the_picker_and_answers_no_block() {
    let (mut fixture, _) = editor();
    fixture.test.catalog(catalog());
    let mut fixture = picking(&fixture, filter(), BlockParent::Root);
    fixture.test.fit_to_content();
    fixture.test.settle();
    assert!(
        fixture.test.card(),
        "it asks the editor that placed it to frame it"
    );

    fixture.test.key(Key::Escape, Modifiers::default());
    fixture.test.settle();
    assert_eq!(
        fixture.test.take_picked(),
        vec![Ok(None)],
        "Escape closes it, answering no block"
    );
}
