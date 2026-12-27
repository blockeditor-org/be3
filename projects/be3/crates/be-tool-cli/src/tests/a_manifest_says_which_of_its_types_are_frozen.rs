use super::*;

#[tokio::test]
async fn a_manifest_says_which_of_its_types_are_frozen() {
    let _modules =
        be_block_type_host::started(be_type_bundle::sources(), be_block_client::Clock::real())
            .await;
    let mut checked = 0;
    for app in be_host_stack::apps::manifests() {
        for block_type in &app.block_types {
            let content_type = Uuid::from_bytes(block_type.content_type());
            let kind = be_block_type_host::kind_of(content_type)
                .unwrap_or_else(|| panic!("{}'s {} is served", app.identity.id, block_type.name));
            assert_eq!(
                block_type.descriptor.frozen, kind.frozen,
                "{}'s {} says frozen {} in its manifest",
                app.identity.id, block_type.name, block_type.descriptor.frozen,
            );
            checked += 1;
        }
    }
    assert!(checked > 0, "no block types were checked");
}
