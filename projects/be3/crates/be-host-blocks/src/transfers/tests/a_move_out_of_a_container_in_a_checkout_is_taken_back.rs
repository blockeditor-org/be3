use super::*;

use be_block_content::{BlockMetadata, ObjectId};
use be_block_repository::{CheckoutContent, masked, scope_mask};
use be_type_presentation::PresentationContent;

/// The content of a presentation in a checkout names its note by the local id every checkout of
/// it does: a move out of it, taken back and made again, and a reorder find it all the same.
#[test]
fn a_move_out_of_a_container_in_a_checkout_is_taken_back() {
    let harness = be_host_testing::Harness::start();
    harness.connect();
    let checkout = block_of(CheckoutContent::CONTENT_TYPE, "Checkout", BlockParent::Root);
    let (local, inside) = (Uuid::new_v4(), Uuid::new_v4());
    let note = masked(local, scope_mask(checkout));
    let mut slides = PresentationContent::default();
    slides.apply(&slides.root().insert(ObjectId::new(), 0, local));
    let mut named = BlockMetadata::named("Note");
    named.insert(&be_block_content::LOCAL_ID, &local);
    let content = slides.written();
    for (block, content_type, parent, metadata, content) in [
        (
            inside,
            PresentationContent::CONTENT_TYPE,
            checkout,
            BlockMetadata::named("Inside"),
            Some(content),
        ),
        (note, NOTE, inside, named, None),
    ] {
        MADE.with_borrow_mut(|made| made.push(be_host_stack::Query::Block(block)));
        ask();
        let parent = BlockParent::Block(parent);
        be_host_stack::create(block, content_type, parent, metadata, content, false);
        be_host_stack::wait_until("the block is listed, editable", |_| {
            be_host_stack::access(block).can_edit().then_some(())
        });
    }
    be_host_stack::hold(inside, PresentationContent::CONTENT_TYPE);
    wait_lists(inside, &[note]);
    let outside = presentation("Outside");
    let (mut transfers, mut host) = (Transfers::default(), Typed::default());

    let source = SidebarDragSource::Block(inside);
    transfers.queue_move(&mut host, Change::own(), note, NOTE, source, outside, false);
    step_until(&mut transfers, &mut host, "moved it", str::is_empty);
    for (undone_in, redo) in [(inside, true), (outside, false)] {
        wait_lists(inside, &[]);
        wait_lists(outside, &[note]);
        step_back(undone_in, false, &mut transfers, &mut host);
        wait_lists(inside, &[note]);
        wait_lists(outside, &[]);
        assert_eq!(parent_now(note), Some(BlockParent::Block(inside)));
        if redo {
            step_back(undone_in, true, &mut transfers, &mut host);
        }
    }
    let named = be_host_stack::content(inside).expect("it is open");
    let named = PresentationContent::decode(named.bytes()).expect("it decodes");
    assert_eq!(BlockContent::references(&named), [local]);
}
