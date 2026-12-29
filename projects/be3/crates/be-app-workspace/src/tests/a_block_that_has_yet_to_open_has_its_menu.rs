use be_sdk_api::{MutesWatch};
use super::*;


/// A block may never open, such as one whose key this account waits for: its tab still has the
/// block's own entries.
#[test]
fn a_block_that_has_yet_to_open_has_its_menu() {
    let (mut fixture, opened) = editor_sized(Some(Vec2::new(1000.0, 600.0)));
    fixture.opens = false;
    fixture.test.set_watched::<MutesWatch>(&Some(Vec::new()));
    show(&mut fixture, opened, None);
    fixture.test.click("dock.editors.menu");
    fixture.settle();
    let document = fixture.test.document();
    let root = document.root().expect("the workspace has a root");
    assert!(find_text(&document, root, "Notifications: All", Match::Contains).is_some());
}
