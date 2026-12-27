use be_block_content::{BlockContent, ChildChange, Root};
use be_block_model::{BlockRef, Document, Model};
use be_sdk_type_api::Change;
use be_sdk_type_api::replicas::exports::Guest as _;
use be_type_workspace::{FolderContent, WorkspaceContent};
use uuid::Uuid;

/// What a newer build wrote: a field no type has (its id in schema.lock is past any type's), which
/// names a block and must be understood.
#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct NewerRoot {
    #[schema(critical)]
    pinned: Option<BlockRef>,
}

impl Root for NewerRoot {
    const CONTENT_TYPE: Uuid = Uuid::nil();
}

/// Every type a container can have, hand-written content as much as a document, refuses to take a
/// child in or let it go where a newer build wrote what must be understood: one that answered it
/// did would have the host take the block out of where it was.
#[test]
fn no_type_answers_that_it_made_a_child_change_to_what_a_newer_build_wrote() {
    let (old, new) = (Uuid::from_u128(0x01d), Uuid::from_u128(0x2e3));
    let newer = Document::new(&NewerRoot {
        pinned: Some(BlockRef(old)),
    });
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
            ] {
                let bytes = Some(newer.to_bytes());
                let made =
                    pollster::block_on(module.apply(content_type, bytes, 1, Change::Child(change)));
                assert!(
                    !matches!(made, Ok(Some(_))),
                    "{content_type} answers that it made {change:?}"
                );
                if format!("{made:?}").contains("newer version") {
                    refusing.push((content_type, change));
                }
            }
        }
    }
    for refuses in [FolderContent::CONTENT_TYPE, WorkspaceContent::CONTENT_TYPE] {
        let deleted = (refuses, ChildChange::Delete(old));
        assert!(refusing.contains(&deleted), "{refuses} says why");
    }
}
