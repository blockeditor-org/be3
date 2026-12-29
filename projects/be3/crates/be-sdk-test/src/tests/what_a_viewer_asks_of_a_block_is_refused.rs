use super::*;

use be_sdk_beui::BlockCommand;

/// The host refuses what an account that may only view a block asks to change of it, so an app
/// that offers a viewer a rename, a move or undo fails its test.
#[test]
fn what_a_viewer_asks_of_a_block_is_refused() {
    let block = Uuid::new_v4();
    let mut test = BeuiTest::<ChildRoot>::editing(block);
    let (host, editor) = (test.host().clone(), test.editor());
    let mut ask = |editable: bool| {
        host.set_editable(editable);
        let _change = editor.set_name(block, Some("renamed".to_owned()));
        editor.set_parent(block, BlockParent::Unfiled);
        editor.undo(block);
        test.run();
        let listed = test.store().block(block).expect("the block is listed");
        (listed.name(), listed.parent, test.take_block_commands())
    };

    assert_eq!(ask(false), (None, None, Vec::new()));
    assert_eq!(
        ask(true),
        (
            Some("renamed".to_owned()),
            Some(BlockParent::Unfiled),
            vec![(block, BlockCommand::Undo)]
        )
    );
}
