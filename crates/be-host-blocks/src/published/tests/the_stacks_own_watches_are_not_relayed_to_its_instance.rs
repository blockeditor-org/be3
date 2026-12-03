use super::*;

/// The watches the block stack publishes itself (`STACK_OWNED`) are published wherever it runs,
/// so a host relays none of them to the stack's instance (`relayed_values`), and the instance
/// takes none relayed (`take_relayed`), keeping its own; every other value goes across.
#[test]
fn the_stacks_own_watches_are_not_relayed_to_its_instance() {
    let _offering = offering();
    let host = |open: MethodId| be_wasm_stack_api::PublishedValue {
        open,
        value: vec![1, 2, open as u8],
    };
    let media = be_sdk_api::MediaWatch::OPEN;
    for open in STACK_OWNED.into_iter().chain([media]) {
        be_host_base::watches::publish_encoded(open, host(open).value);
    }
    let (_, values) = relayed_values();
    for open in STACK_OWNED {
        assert!(
            values.iter().all(|value| value.open != open),
            "{open} is not relayed"
        );
    }
    assert!(values.contains(&host(media)), "the rest is");

    let own = vec![9];
    for open in STACK_OWNED {
        be_host_base::watches::publish_encoded(open, own.clone());
    }
    take_relayed(be_wasm_stack_api::PublishedValues {
        generation: 2,
        offer: offer(),
        values: STACK_OWNED
            .into_iter()
            .chain([media])
            .map(|open| be_wasm_stack_api::PublishedValue {
                open,
                value: vec![7],
            })
            .collect(),
    });
    let published: Published = be_host_base::watches::published().into_iter().collect();
    for open in STACK_OWNED {
        assert_eq!(
            published[&open].as_ref(),
            &own,
            "{open} stays the instance's own"
        );
    }
    assert_eq!(published[&media].as_ref(), &vec![7]);
    forget_served_offer();
}
