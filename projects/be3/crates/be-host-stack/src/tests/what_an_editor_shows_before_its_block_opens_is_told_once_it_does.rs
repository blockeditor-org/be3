use super::*;
use be_sdk_type_guest::editor::FromEditor;

const CURSOR: Uuid = Uuid::from_u128(0xc0);
const LOOKING: Uuid = Uuid::from_u128(0xc1);

#[test]
fn what_an_editor_shows_before_its_block_opens_is_told_once_it_does() {
    let harness = Harness::relayed();
    harness.connect();
    let block = Uuid::new_v4();
    let shows = |block: Uuid, editor: u64, kind: Uuid, value: u8| {
        let said = FromEditor::ShowPresence {
            kind,
            value: Some(vec![value]),
        };
        from_editor(block, editor, "", &said.encode());
    };

    // Nowhere yet, so nothing opens.
    attach(block, CounterContent::CONTENT_TYPE, 1, true);
    attach(block, CounterContent::CONTENT_TYPE, 2, true);
    shows(block, 1, CURSOR, 1);
    shows(block, 2, CURSOR, 2);
    detach(block, 2);
    wait_until("took what was said", |_| status().unsaved == 0);
    let mut outside = Outside::counter(&harness, block);
    outside.until("saw the cursor of the editor still there", |seen| {
        let mut shown = seen.presence.iter();
        shown.any(|peer| peer.kind == CURSOR && peer.value == [1])
    });

    let joining = Uuid::new_v4();
    let mut outside = Outside::counter(&harness, joining);
    wait_until("heard of the other", |shared| {
        shared.graph.get(joining).is_some()
    });
    harness.relay().hold_answers(true);
    let mut joins = harness.joins(joining);
    attach(joining, CounterContent::CONTENT_TYPE, 1, true);
    runtime()
        .block_on(joins.wait_for(|joins| *joins > 0))
        .expect("opening the block asked to join its session");
    shows(joining, 1, CURSOR, 1);
    detach(joining, 1);
    attach(joining, CounterContent::CONTENT_TYPE, 1, true);
    shows(joining, 1, LOOKING, 1);
    wait_until("took what was said", |_| status().unsaved == 0);
    harness.relay().hold_answers(false);
    outside.until("saw what is shown since it was watched again", |seen| {
        let shows = |kind: Uuid| seen.presence.iter().any(|peer| peer.kind == kind);
        assert!(!shows(CURSOR), "the cursor left with its editor");
        shows(LOOKING)
    });
}
