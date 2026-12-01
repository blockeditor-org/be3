use super::*;
use uuid::Uuid;

use be_block_content::{BlockContent, BlockMetadata};
use be_block_graph::BlockParent;
use be_block_repository::CheckoutContent;
use be_block_repository::{masked, scope_mask};
use be_sdk_api::clipboard::ClipBody;
use be_type_text::TextContent;

/// What a root relays of what an editor in a checkout told the shell (`Forwarded::shell_told`)
/// names blocks by the editor's local ids, which cross to the real blocks as a `Tell` be-host
/// hears from its own apps does: what it copied, and what a picker picked.
#[test]
fn what_a_root_relays_from_a_checkout_names_the_real_blocks() {
    let harness = be_host_testing::Harness::start();
    harness.connect();
    let (checkout, local, elsewhere) = (Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4());
    let copy = masked(local, scope_mask(checkout));
    be_host_stack::create(
        checkout,
        CheckoutContent::CONTENT_TYPE,
        BlockParent::Root,
        BlockMetadata::default(),
        None,
        false,
    );
    be_host_stack::create(
        copy,
        TextContent::CONTENT_TYPE,
        BlockParent::Block(checkout),
        {
            let mut metadata = BlockMetadata::default();
            metadata.insert(&be_block_content::LOCAL_ID, &local);
            metadata
        },
        None,
        false,
    );
    let instances = placed_on(copy, TextContent::CONTENT_TYPE);

    let told = |refs: Vec<Uuid>, picked: Uuid| {
        (
            INSTANCE,
            vec![
                ShellMessage::Copy(be_sdk_api::shell_types::ClipOffer {
                    serial: 1,
                    items: vec![be_sdk_api::OfferedClipItem {
                        format: "be3/any-format".to_owned(),
                        body: Some(ClipBody {
                            data: vec![1, 2, 3],
                            refs,
                        }),
                    }],
                }),
                ShellMessage::Picked(Ok(Some(be_sdk_api::PickedBlock {
                    block_id: picked.into_bytes(),
                    block_type: TextContent::CONTENT_TYPE.into_bytes(),
                    linked: false,
                    named: false,
                    placed: false,
                }))),
            ],
        )
    };
    let mut relayed = told(vec![local, elsewhere], local);
    instances.translate(&mut relayed, true);
    assert_eq!(
        relayed,
        told(vec![copy, elsewhere], copy),
        "a relayed copy and pick name the real blocks"
    );
}
