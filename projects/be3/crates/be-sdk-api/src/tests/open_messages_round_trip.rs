use super::*;

#[test]
fn open_messages_round_trip() {
    let message = Opening {
        instance: EditorInstanceId(9),
        editor: [7; 16],
        account_id: [3; 16],
        organization_id: [4; 16],
        client_id: [5; 16],
        offers_share: true,
        kind: OpeningKind::Block(OpenBlock {
            block_id: [1; 16],
            block_type: [2; 16],
            view_block: Some([6; 16]),
            page_origin: String::new(),
            host_palette: false,
        }),
        context: EditorContext {
            editable: true,
            presenting: false,
            presence: true,
            focus: None,
            hosting: blocks::HostingHere::No,
            size: Some(Vec2 { x: 320.0, y: 180.0 }),
            artifact: Vec::new(),
        },
    };
    round_trips(&message);
}
