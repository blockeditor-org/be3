use be_sdk_beui::beui::{Key, Modifiers};
use be_sdk_beui::{BlockParent, ChildContent, CreationProgress, Failure};

use super::*;

/// Until the app that makes the block has begun, closing the picker drops it. From then on the block
/// is there whatever is closed, and is answered.
#[test]
fn a_pick_closed_before_its_block_is_begun_makes_none() {
    let (mut beside, _) = editor();
    beside.test.catalog(catalog());
    let making = |progress: CreationProgress| {
        let mut fixture = picking(&beside, filter(), BlockParent::Root);
        fixture.settle();
        fixture
            .test
            .click(format!("picker.new.{TEMPLATE_EDITOR}/main"));
        fixture.settle();
        report_creation(&mut fixture, progress);
        fixture.test.key(Key::Escape, Modifiers::NONE);
        fixture.settle();
        assert!(!fixture.test.shown("picker.search"), "the list is closed");
        fixture
    };
    let creates = |fixture: &Fixture<PickerRoot>| {
        let children = fixture.test.children().iter();
        children
            .filter(|placed| matches!(placed.content, ChildContent::Creation { .. }))
            .count()
    };

    let mut fixture = making(CreationProgress::Uncommitted);
    assert_eq!(fixture.test.take_picked(), [Ok(None)]);
    assert_eq!(creates(&fixture), 0, "what would make it is let go of");

    let mut fixture = making(CreationProgress::Working);
    assert!(fixture.test.take_picked().is_empty() && creates(&fixture) == 1);
    let created = Uuid::new_v4();
    report_creation(&mut fixture, CreationProgress::Created(created));
    let picked = fixture.test.take_picked();
    assert!(
        matches!(picked.as_slice(), [Ok(Some(picked))] if picked.block_id == created),
        "answered {picked:?}"
    );

    let mut fixture = making(CreationProgress::Working);
    let why = "the disk is full".to_owned();
    report_creation(&mut fixture, CreationProgress::Failed(why.clone()));
    assert_eq!(
        fixture.test.take_picked(),
        [Err(Failure::Failed(why))],
        "what asked says why, as the picker is closed"
    );
}
