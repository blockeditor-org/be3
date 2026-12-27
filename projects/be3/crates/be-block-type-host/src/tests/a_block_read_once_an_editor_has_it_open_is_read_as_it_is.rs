use super::*;

/// An editor opened it, and nothing changes it after the host asks to read it too: as a device's
/// new display settings, made and opened by the settings' own editor first.
#[test]
fn a_block_read_once_an_editor_has_it_open_is_read_as_it_is() {
    use be_type_example_counter::CounterContent;
    with_test_types(async |peer, shared, mut replicas| {
        let block = peer
            .create::<CounterContent>(BlockParent::Root)
            .await
            .expect("the counter is made");
        let kind = CounterContent::CONTENT_TYPE;
        replicas
            .open((&peer, &shared), block, kind, false)
            .await
            .expect("the block opens");
        replicas.attach(block, 7, true);
        replicas
            .content((&peer, &shared), block)
            .await
            .expect("the counter is open");
        replicas.pump((&peer, &shared)).await;
        assert!(
            shared.lock().unwrap().contents.is_empty(),
            "only an editor wants it"
        );

        replicas
            .open((&peer, &shared), block, kind, true)
            .await
            .expect("the block is open");
        step_until_replicas(
            &peer,
            &shared,
            &mut replicas,
            "read the counter",
            |_, shared| shared.lock().unwrap().contents.contains_key(&block),
        )
        .await;
    });
}
