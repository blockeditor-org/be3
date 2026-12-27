use be_block_content::{BlockContent, ChildChange};
use be_sdk_type_api::Change;
use be_sdk_type_api::replicas::exports::Guest as _;
use be_type_workspace::{FolderContent, WorkspaceContent};
use uuid::Uuid;

/// A document whose root holds nothing but field 100, which holds nothing and must be understood.
const NEWER: [u8; 5] = [0x18, 3, 0x00, 0x91, 0x03];

/// Every type a container can have, hand-written content as much as a document, refuses to take a
/// child in or let it go where a newer build wrote what must be understood: one that answered it
/// did would have the host take the block out of where it was.
#[test]
fn no_type_answers_that_it_made_a_child_change_to_what_a_newer_build_wrote() {
    let (old, new) = (Uuid::from_u128(0x01d), Uuid::from_u128(0x2e3));
    let mut refusing = Vec::new();
    for module in crate::modules()
        .into_iter()
        .chain([be_sdk_type_host::block_types()])
    {
        for content_type in module.types().into_iter().map(|info| info.content_type) {
            for change in [
                ChildChange::Add(new),
                ChildChange::Delete(old),
                ChildChange::Replace { old, new },
                ChildChange::Reorder {
                    block: old,
                    after: None,
                },
            ] {
                let bytes = Some(NEWER.to_vec());
                let made =
                    pollster::block_on(module.apply(content_type, bytes, 1, Change::Child(change)));
                assert!(
                    !matches!(made, Ok(Some(_))),
                    "{content_type} answers that it made {change:?}"
                );
                if format!("{made:?}").contains("newer version") {
                    refusing.push(content_type);
                }
            }
        }
    }
    for refuses in [FolderContent::CONTENT_TYPE, WorkspaceContent::CONTENT_TYPE] {
        assert!(refusing.contains(&refuses), "{refuses} says why");
    }
}
