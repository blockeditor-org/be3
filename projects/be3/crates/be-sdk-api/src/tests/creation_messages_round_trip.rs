use super::*;

#[test]
fn creation_messages_round_trip() {
    let message = Opening {
        instance: EditorInstanceId(2),
        editor: Uuid::from_bytes([1; 16]),
        account_id: Uuid::from_bytes([3; 16]),
        organization_id: Uuid::from_bytes([4; 16]),
        client_id: Uuid::from_bytes([5; 16]),
        settings: vec![(Uuid::from_bytes([6; 16]), Uuid::from_bytes([7; 16]))],
        offers_share: true,
        kind: OpeningKind::Creation(OpenCreation {
            template: "title-slide".into(),
        }),
        context: EditorContext::default(),
    };
    round_trips(&message);
}
