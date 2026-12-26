use be_sdk_beui::beui::{Key, Modifiers};
use be_sdk_beui::{AccessGrant, AccessLevel, AccessListing, ShellDialog};
use be_sdk_test::HostCall;

use super::*;

#[test]
fn on_a_phone_the_share_sheet_keeps_its_people_as_it_slides_out() {
    let (mut fixture, block) = editor_sized(Some(Vec2::new(390.0, 844.0)));
    fixture.test.show_dialog(block, ShellDialog::Share);
    fixture.settle();
    let listing = fixture
        .test
        .take_requests()
        .into_iter()
        .find_map(|call| match call {
            HostCall::ListAccess { reply, .. } => Some(reply),
            _ => None,
        })
        .expect("opening the share dialog asks who can open the block");
    fixture.test.answer(
        listing,
        Ok(AccessListing {
            grants: vec![AccessGrant {
                account: Uuid::from_u128(0x3a_00c0).into_bytes(),
                email: "ada@example.org".to_owned(),
                display_name: "Ada".to_owned(),
                administrator: false,
                author: false,
                granted: Some(AccessLevel::Edit),
                inherited: AccessLevel::None,
                effective: AccessLevel::Edit,
                source: Some(block.into_bytes()),
                waiting: false,
                through_link: false,
                guest: false,
            }],
            company: false,
            set_inside: 0,
            levels: Vec::new(),
            host: None,
            offered: None,
        }),
    );
    fixture.test.settle();
    assert!(fixture.says("Ada"));

    fixture.test.key(Key::Escape, Modifiers::NONE);
    let mut frames = 0;
    while fixture.test.shown("sheet.handle") {
        assert!(fixture.says("Ada"), "its people go with it");
        fixture.test.step(Vec::new());
        frames += 1;
    }
    assert!(frames > 5, "it slid out over {frames} frames");
}
