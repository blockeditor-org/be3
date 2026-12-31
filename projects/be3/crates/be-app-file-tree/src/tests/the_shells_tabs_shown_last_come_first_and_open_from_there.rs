use be_sdk_api::{DockMessage, DockRequest};

use super::*;

#[test]
fn the_shells_tabs_shown_last_come_first_and_open_from_there() {
    for (phone, painting) in [
        (false, "the_shells_tabs_shown_last_come_first"),
        (true, "the_shells_tabs_shown_last_come_first_on_a_phone"),
    ] {
        let mut fixture = beside_tabs(phone, &[&[11], &[12, 13, 14], &[15]]);
        let tab = |number: u128| {
            let card = format!("file-tree.recent.{}", Uuid::from_u128(1000 + number));
            match phone {
                true => card,
                false => format!("{card}.row"),
            }
        };
        assert!(fixture.says("Recent"));
        assert!(
            fixture.says("with Note 13, Note 14"),
            "a tab of several names the one it showed and then the others"
        );
        assert!(!fixture.test.shown(&tab(13)), "each tab is one row");
        fixture.test.snapshot(painting);

        fixture.test.click(tab(12));
        fixture.settle();
        let opens = fixture.test.take_opens();
        let opens: Vec<_> = opens.iter().map(|open| (open.block_id, open.via)).collect();
        assert_eq!(
            opens,
            [(Uuid::from_u128(1012), Some(SHELL))],
            "the shell is asked for the tab, by the view of its document"
        );

        if phone {
            fixture.test.click("file-tree.recent.all");
            fixture.settle();
            let asked = fixture.test.take_dock_messages();
            assert!(
                asked.iter().any(|message| matches!(
                    message,
                    DockMessage::Request(asked) if asked.request == DockRequest::Switch
                )),
                "See all opens the list of them all: {asked:?}"
            );
            continue;
        }
        fixture.test.key(Key::Enter, Modifiers::NONE);
        fixture.settle();
        let opens = fixture.test.take_opens();
        let opens: Vec<_> = opens
            .iter()
            .map(|open| (open.block_id, open.keyboard))
            .collect();
        assert_eq!(
            opens,
            [(Uuid::from_u128(1012), true)],
            "Enter goes on in it, as in any file"
        );
    }
}
