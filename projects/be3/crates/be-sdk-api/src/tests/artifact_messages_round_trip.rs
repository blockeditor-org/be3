use super::*;

#[test]
fn artifact_messages_round_trip() {
    let opening = |kind| Opening {
        instance: EditorInstanceId(3),
        editor: Uuid::from_bytes([6; 16]),
        account_id: Uuid::from_bytes([3; 16]),
        organization_id: Uuid::from_bytes([4; 16]),
        client_id: Uuid::from_bytes([5; 16]),
        settings: vec![(Uuid::from_bytes([6; 16]), Uuid::from_bytes([7; 16]))],
        offers_share: true,
        kind,
        context: EditorContext {
            artifact: b"{\"scale\":2}".to_vec(),
            ..EditorContext::default()
        },
    };
    let artifact = OpenArtifact {
        block_id: Uuid::from_bytes([1; 16]),
        block_type: Uuid::from_bytes([2; 16]),
        source: Uuid::from_bytes([7; 16]),
        exporter: "png".to_owned(),
    };
    let messages = [
        opening(OpeningKind::Artifact(artifact.clone())),
        opening(OpeningKind::ArtifactSettings(artifact)),
        opening(OpeningKind::Export(OpenExport {
            block_id: Uuid::from_bytes([7; 16]),
            block_type: Uuid::from_bytes([8; 16]),
            request: ExportRequest {
                exporter: "svg".to_owned(),
                settings: b"{}".to_vec(),
            },
        })),
    ];
    for message in messages {
        round_trips(&message);
    }
}
