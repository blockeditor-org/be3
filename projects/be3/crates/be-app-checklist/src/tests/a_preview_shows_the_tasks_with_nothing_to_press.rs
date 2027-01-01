use super::*;
use be_sdk_beui::beui::Vec2;
use be_sdk_beui::testing::{Host, open};

/// Where a checklist is embedded or in a tile it is a picture of its tasks, with no field to add
/// one by and no filters.
#[test]
fn a_preview_shows_the_tasks_with_nothing_to_press() {
    let host = Host::default();
    host.set_editable(true);
    let mut preview = BeuiTest::<ChecklistRoot>::preview(open(&host, Uuid::new_v4()))
        .with_size(Vec2::new(440.0, 480.0));
    preview.store().register(be_type_checklist::registrations());
    let mut content = ChecklistContent::default();
    for (text, done) in [("Pack the tent", true), ("Buy gas", false)] {
        let (id, add) = ChecklistModel::add(text);
        content.apply(&add);
        content.apply(&ChecklistModel::set_done(id, done));
    }
    preview.hold(None, content);
    preview.run();
    assert!(preview.document().find_test_id("checklist.draft").is_none());
    assert!(
        preview
            .document()
            .find_test_id("checklist.filter.all")
            .is_none()
    );
    preview.snapshot("a_checklist_as_a_preview");
}
