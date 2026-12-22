use super::*;

use be_sdk_api::OpeningKind;

/// A host component (the manifest's `hosts`) opens on its block as its host
/// (`opening-kind.host`), not as an editor of it (projects/be3/guides/apps/host_services.md,
/// "Host components").
#[test]
fn a_host_component_opens_as_its_blocks_host() {
    let host = Uuid::from_u128(7);
    let block = EditorBlock {
        id: Uuid::from_u128(1),
        block_type: Uuid::from_u128(2),
        view_block: None,
    };
    let outside = InstanceHost::default();
    let mut serving = Serving::default();
    serving.connect(Uuid::nil(), &Arc::default());
    serving.take_in(EditorInstanceId(1), InstanceRole::Host(host, block));
    let told = serving.pass(&outside, &mut NoScreens(&outside));
    let opening = told
        .iter()
        .find_map(|message| match message {
            Outbound::Open(opening) => Some(opening),
            _ => None,
        })
        .expect("the host component opens");
    assert_eq!(opening.editor, host.into_bytes());
    assert!(matches!(
        &opening.kind,
        OpeningKind::Host(open)
            if open.block_id == block.id.into_bytes()
                && open.block_type == block.block_type.into_bytes()
    ));
}
