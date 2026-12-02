use be_wasm_stack_api::{Shown, ShownBlock, embed::exports::stack};

use super::*;

/// The stack's instance takes `be3:stack`'s editor calls: it names no editor for a block
/// (`editor-of`) and opens none (`open-editor`), saying why, until it serves them.
#[test]
fn the_stacks_instance_says_why_it_opens_no_editor_yet() {
    let directory = std::env::temp_dir().join(format!(
        "be-host-stack-instance-editors-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).expect("the guest's directory is made");
    let shown = Shown::Block(ShownBlock {
        block: *uuid::Uuid::new_v4().as_bytes(),
        editor: None,
        view_block: None,
    });

    let mut served = Served::new(directory.clone());
    let editor = stack::editor_of(&mut served.connection, shown.clone());
    assert_eq!(
        served.answer(editor),
        Err("the block stack serves no editors yet".to_owned())
    );
    let opened = stack::open_editor(&mut served.connection, 1, shown);
    assert_eq!(
        served.answer(opened).map(|opened| opened.editor),
        Err("the block stack serves no editors yet".to_owned())
    );
    let _ = std::fs::remove_dir_all(&directory);
}
