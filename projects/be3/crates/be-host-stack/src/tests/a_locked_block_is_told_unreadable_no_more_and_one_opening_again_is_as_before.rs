use be_block_content::Misread;
use be_block_type_host::Host;
use be_sdk_type_api::{Status, UndoState};

use super::*;

/// A block that lacks its key is shown as locked, with no bar of its content, whatever was said of
/// it before. One that opens again keeps its bar until it has opened.
#[test]
fn a_locked_block_is_told_unreadable_no_more_and_one_opening_again_is_as_before() {
    let block = Uuid::from_u128(1);
    let shared = std::sync::Arc::new(std::sync::Mutex::new(Shared::default()));
    let says = |status| Shared::status(&shared, block, &status, false);
    let told = || {
        let held = shared.lock().unwrap();
        (
            held.unreadable.contains_key(&block),
            held.part_unread.get(&block).copied(),
        )
    };
    let unreadable = |misread| Status {
        unreadable: Some("why".to_owned()),
        misread,
        ..Status::default()
    };
    let part = Status {
        undo: Some(UndoState {
            can_undo: false,
            can_redo: false,
            restarted_at: None,
            lost_edits: None,
        }),
        misread: Some(Misread::Damaged),
        ..Status::default()
    };
    says(unreadable(Some(Misread::Damaged)));
    assert_eq!(told(), (true, None));
    Shared::set_locked(&shared, block, true);
    says(unreadable(None));
    assert_eq!(told(), (false, None));

    Shared::set_locked(&shared, block, false);
    says(part.clone());
    assert_eq!(told(), (false, Some(Misread::Damaged)));
    says(Status::default());
    assert_eq!(told(), (false, Some(Misread::Damaged)));
    says(Status {
        misread: None,
        ..part
    });
    assert_eq!(told(), (false, None));
}
