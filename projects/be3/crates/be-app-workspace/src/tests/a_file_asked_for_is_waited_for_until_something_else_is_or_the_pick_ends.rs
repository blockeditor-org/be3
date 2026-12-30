use std::cell::RefCell;

use be_sdk_beui::beui::{Key, Modifiers};
use be_sdk_beui::{BlockParent, FileFilter, TemplateDescriptor};
use be_sdk_test::HostCall;

use super::*;

/// Only the file asked for last is waited for, and none once the pick ends: a file chosen in a
/// chooser left open makes no block that nothing holds.
#[test]
fn a_file_asked_for_is_waited_for_until_something_else_is_or_the_pick_ends() {
    let mut types = catalog();
    types.templates[0].file = Some(FileFilter::new("Images", &["png"], &["image/*"]));
    let sound = Uuid::from_u128(0x0b49);
    let sounds = TemplateDescriptor {
        template: "sound".to_owned(),
        name: "Sound".to_owned(),
        block_type: sound,
        ..types.templates[0].clone()
    };
    types.templates.push(sounds);
    let (mut fixture, _) = editor();
    fixture.test.catalog(types);
    let mut fixture = picking(&fixture, filter(), BlockParent::Unfiled);
    fixture.settle();
    fixture.test.take_requests();
    // What the host still waits on, left for it: a call withdrawn is not among them.
    let asked = |fixture: &mut Fixture<_>| {
        let kinds = RefCell::new(Vec::new());
        fixture.test.take_requests_where::<()>(|call| {
            if let HostCall::ImportBlocks { kind, .. } = &call {
                kinds.borrow_mut().push(*kind);
            }
            Err(call)
        });
        kinds.into_inner()
    };

    fixture
        .test
        .click(format!("picker.new.{TEMPLATE_EDITOR}/main"));
    fixture.settle();
    fixture
        .test
        .click(format!("picker.new.{TEMPLATE_EDITOR}/sound"));
    fixture.settle();
    assert!(fixture.says("Importing\u{2026}") && fixture.says("Note") && !fixture.says("Sound"));
    assert_eq!(asked(&mut fixture), [Some(sound)]);

    fixture
        .test
        .click(format!("picker.new.{TEMPLATE_EDITOR}/main"));
    fixture.settle();
    fixture.test.key(Key::Escape, Modifiers::NONE);
    fixture.settle();
    assert_eq!(fixture.test.take_picked(), [Ok(None)]);
    assert_eq!(asked(&mut fixture), []);
}
