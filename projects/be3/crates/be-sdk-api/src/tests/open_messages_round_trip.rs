use super::*;

#[test]
fn open_messages_round_trip() {
    let message = Opening {
        instance: EditorInstanceId(9),
        editor: Uuid::from_bytes([7; 16]),
        account_id: Uuid::from_bytes([3; 16]),
        organization_id: Uuid::from_bytes([4; 16]),
        client_id: Uuid::from_bytes([5; 16]),
        settings: vec![(Uuid::from_bytes([6; 16]), Uuid::from_bytes([7; 16]))],
        offers_share: true,
        kind: OpeningKind::Block(OpenBlock {
            block_id: Uuid::from_bytes([1; 16]),
            block_type: Uuid::from_bytes([2; 16]),
            view_block: Some(Uuid::from_bytes([6; 16])),
            page_origin: String::new(),
            host_palette: false,
        }),
        context: EditorContext {
            editable: true,
            presence: true,
            focus: None,
            hosting: blocks::HostingHere::No,
            artifact: Vec::new(),
        },
    };
    round_trips(&message);
}
