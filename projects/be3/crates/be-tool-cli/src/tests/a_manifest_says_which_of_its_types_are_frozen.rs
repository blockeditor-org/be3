#[tokio::test]
async fn a_manifest_says_which_of_its_types_are_frozen() {
    let _modules =
        be_block_type_host::started(be_type_bundle::sources(), be_block_client::Clock::real())
            .await;
    let mut checked = 0;
    for app in be_host_stack::apps::manifests() {
        for block_type in &app.block_types {
            let content_type = block_type.content_type();
            assert_eq!(
                block_type.descriptor.frozen,
                be_block_type_host::kind_of(content_type).is_some_and(|kind| kind.frozen),
                "{}'s {} says frozen {} in its manifest",
                app.identity.id,
                block_type.name,
                block_type.descriptor.frozen,
            );
            checked += 1;
        }
    }
    assert!(checked > 0, "no block types were checked");
}
