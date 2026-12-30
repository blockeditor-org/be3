use super::*;
use be_sdk_type_guest::editor::FromEditor;

const CURSOR: Uuid = Uuid::from_u128(0xc0);

#[test]
fn what_a_device_shows_is_what_the_last_of_its_editors_to_say_shows() {
    let harness = Harness::start();
    let block = Uuid::new_v4();
    let mut outside = Outside::counter(&harness, block);

    harness.connect();
    open(block, CounterContent::CONTENT_TYPE);
    wait_for_count(block, 0);
    let editors = [1, 2, 3];
    for editor in editors {
        attach(block, CounterContent::CONTENT_TYPE, editor, true);
    }
    let shows = |editor: u64, value: Option<u8>| {
        let value = value.map(|value| vec![value]);
        let said = FromEditor::ShowPresence {
            kind: CURSOR,
            value,
        };
        from_editor(block, editor, "", &said.encode());
    };
    let mut sees = |value: Option<u8>| {
        outside.until("saw what this device shows", |seen| {
            let mut shown = seen.presence.iter();
            shown.all(|peer| Some(&peer.value[..]) == value.as_ref().map(std::slice::from_ref))
                && seen.presence.len() == usize::from(value.is_some())
        });
    };

    shows(1, Some(1));
    shows(2, Some(2));
    shows(3, Some(3));
    sees(Some(3));
    // The tab behind another says it shows none, after the one in front said what it does.
    shows(2, None);
    shows(1, Some(4));
    sees(Some(4));
    shows(1, None);
    sees(Some(3));
    shows(1, Some(5));
    sees(Some(5));
    detach(block, 1);
    sees(Some(3));
    detach(block, 3);
    sees(None);
}
