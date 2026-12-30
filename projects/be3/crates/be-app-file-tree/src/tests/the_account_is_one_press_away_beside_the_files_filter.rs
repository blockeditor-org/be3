use be_sdk_beui::{ChildContent, HostPanel};

use super::*;

#[test]
fn the_account_is_one_press_away_beside_the_files_filter() {
    for mut fixture in [editor(), phone()] {
        fixture.settle();

        fixture.test.click("file-tree.host-menu");
        fixture.settle();

        assert!(
            fixture
                .test
                .placed(|content| *content == ChildContent::Host(HostPanel::Menu))
                .is_some(),
            "the account button places the app's menu in a view it anchored"
        );
    }
}
