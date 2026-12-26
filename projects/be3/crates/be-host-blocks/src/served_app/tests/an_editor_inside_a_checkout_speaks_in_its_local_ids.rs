use super::*;

use be_block_graph::BlockParent;
use be_sdk_api::clipboard::ClipBody;
use be_sdk_api::{BlockCommand, BlockQuery, PickedBlock};
use be_type_text::TextContent;

/// The block, by the id the editor hears, and its parent, that `editor` is told of `asked`.
fn told(editor: &mut Editor, asked: Uuid) -> (Uuid, Option<BlockLocation>) {
    let told = editor.watch(BlockSubject::Blocks(BlockQuery::Block(asked.into_bytes())));
    let listed = || match told.borrow().last() {
        Some(BlockValue::Blocks(Ok(listed))) => listed.first().cloned(),
        _ => None,
    };
    editor.until("the block is told", |_| listed().is_some());
    let listed = listed().expect("just checked");
    (Uuid::from_bytes(listed.block_id), listed.parent)
}

/// An editor in a checkout names blocks by the checkout's local ids: what it asks, what it is
/// told, and what its root relays of what it told the shell all cross to and from the real
/// blocks. An editor outside every checkout names the real ones.
#[test]
fn an_editor_inside_a_checkout_speaks_in_its_local_ids() {
    let harness = be_host_testing::Harness::start();
    harness.connect();
    let local = Uuid::new_v4();
    let (checkout, copy, elsewhere) = checked_out(local);
    let in_checkout = Some(BlockLocation::Block(checkout.into_bytes()));
    let mut editor = Editor::open(copy, TextContent::CONTENT_TYPE);
    assert_eq!(told(&mut editor, local), (local, in_checkout.clone()));
    assert_eq!(told(&mut editor, elsewhere).0, elsewhere);

    let made = Uuid::new_v4();
    let within = BlockLocation::Block(local.into_bytes());
    assert_eq!(editor.create(made, within, Vec::new()), Some(Ok(())));
    assert_eq!(
        be_host_stack::node(made).and_then(|node| node.parent),
        Some(BlockParent::Block(copy)),
        "made in the real block"
    );

    editor.served.shell_told(
        editor.instance,
        vec![
            ShellMessage::Copying(1),
            ShellMessage::Copy(be_sdk_api::shell_types::CopiedItems {
                copy: 1,
                items: vec![be_sdk_api::ClipItem::of_body(
                    "be3/any-format".to_owned(),
                    ClipBody {
                        data: vec![1, 2, 3],
                        refs: vec![local, elsewhere],
                    },
                )],
            }),
            ShellMessage::Picked(Ok(Some(PickedBlock {
                block_id: local.into_bytes(),
                block_type: TextContent::CONTENT_TYPE.into_bytes(),
                linked: false,
                named: false,
                placed: false,
            }))),
        ],
    );
    let asked = editor.services.take(usize::MAX);
    let [(_, _, crate::instance_services::Asked::Copy(copied))] = asked.as_slice() else {
        panic!("one copy, got {asked:?}");
    };
    assert_eq!(
        copied[0].refs,
        [copy, elsewhere],
        "a relayed copy names the real blocks"
    );
    let picked = editor.served.picked(editor.instance);
    assert_eq!(
        picked
            .and_then(Result::ok)
            .flatten()
            .map(|pick| pick.block_id),
        Some(copy.into_bytes()),
        "and so does a pick"
    );
    let mut dragged = local.into_bytes();
    editor.served.translate(editor.instance, &mut dragged, true);
    assert_eq!(Uuid::from_bytes(dragged), copy, "a block dragged out of it");
    editor
        .served
        .translate(editor.instance, &mut dragged, false);
    assert_eq!(Uuid::from_bytes(dragged), local, "and one dragged into it");

    let mut outside = Editor::open(elsewhere, TextContent::CONTENT_TYPE);
    assert_eq!(told(&mut outside, copy), (copy, in_checkout));
    let moved = outside.ask(|| {
        blocks::act(
            copy.into_bytes(),
            BlockCommand::SetParent(BlockLocation::Block(checkout.into_bytes())),
        )
    });
    assert_eq!(moved.take(), Some(Ok(())), "it names the real block");
}
