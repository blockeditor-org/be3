use be_block_content::{BlockContent, ChildChange, LiveEdit, Root};
use be_block_model::{BlockRef, Document, LatestMap, Model, ObjectId};
use uuid::Uuid;

use crate::{ChatContent, ChatHeader, Draft};

/// `ChatHeader` as a newer build writes it: with something more that must be understood.
#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct NewerHeader {
    drafts: LatestMap<Uuid, Draft>,
    #[schema(critical)]
    pinned: bool,
}

impl Root for NewerHeader {
    const CONTENT_TYPE: Uuid = ChatHeader::CONTENT_TYPE;
}

/// The chat's content is no document of its own, but answers for its header's: a draft moved out
/// of it is refused rather than said to be gone while the chat lists it still.
#[test]
fn a_draft_stays_in_a_chat_a_newer_build_changed() {
    let (block, author) = (Uuid::from_u128(1), Uuid::from_u128(2));
    let mut newer = Document::new(&NewerHeader {
        pinned: true,
        ..NewerHeader::default()
    });
    let stamp = newer
        .field(ObjectId::ROOT, NewerHeader::DRAFTS)
        .next(&block, 0, author);
    let draft = Draft {
        block: BlockRef(block),
        author,
    };
    let put = NewerHeader::DRAFTS.put(ObjectId::ROOT, &block, Some(&draft), stamp);
    newer.apply(&put.into());

    let mut chat = ChatContent::decode(&newer.to_bytes()).expect("a chat");
    let taken = chat
        .child_operations(ChildChange::Delete(block), 0)
        .expect("the draft is listed");
    assert!(chat.refuses_child(&taken, &[block]).is_some());
    chat.apply(&taken[0]);
    assert!(
        chat.child_operations(ChildChange::Delete(block), 0)
            .is_some()
    );
}
