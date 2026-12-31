use be_sdk_api::{AccountStanding, StandingWatch};
use be_sdk_beui::AccountRole;

use super::*;

#[test]
fn a_guest_s_home_is_what_is_shared_with_it() {
    for mut fixture in [editor(), phone()] {
        fixture.test.set_watched::<StandingWatch>(&AccountStanding {
            role: Some(AccountRole::Guest),
            ..Default::default()
        });
        fixture.settle();
        assert!(fixture.test.shown("file-tree.shared.row"));
        for none in ["unfiled.row", "deleted.row", "new-workspace.row", "new"] {
            assert!(
                !fixture.test.shown(&format!("file-tree.{none}")),
                "a guest has no {none}"
            );
        }
    }
}
