use super::*;

use be_block_content::LiveEdit;
use be_sdk_type_guest::editor::FromEditor;
use be_type_presentation::PresentationContent;

/// A slide a person adds to a presentation, whose note then moves on to another: two undos, one
/// right after the other, take both back, the second once the first put the slide back for it to
/// take out. So do two redos.
#[test]
fn a_second_undo_waits_for_the_move_before_it() {
    let harness = be_host_testing::Harness::start();
    harness.connect();
    let [first, second] = ["First", "Second"].map(presentation);
    let (mut transfers, mut host) = (Transfers::default(), Typed::default());
    let note = block_of(NOTE, "Note", BlockParent::Block(first));
    let added = PresentationContent::default()
        .child_operations(ChildChange::Add(note), 1)
        .expect("a presentation takes a note");
    be_host_stack::attach(first, PresentationContent::CONTENT_TYPE, 7, true);
    for operation in added {
        let operate = FromEditor::Operate {
            gesture: None,
            operation: PresentationContent::encode_operation(&operation),
        };
        be_host_stack::from_editor(first, 7, "", &operate.encode());
    }
    wait_lists(first, &[note]);
    let source = SidebarDragSource::Block(first);
    transfers.queue_move(&mut host, Change::own(), note, NOTE, source, second, false);
    step_until(&mut transfers, &mut host, "moved it", str::is_empty);

    let commands = [
        (be_sdk_api::BlockCommand::Undo, first, &[][..]),
        (be_sdk_api::BlockCommand::Redo, second, &[note][..]),
    ];
    for (command, parent, there) in commands {
        for _ in 0..2 {
            transfers.queue(&mut host, None, first, command.clone());
        }
        step_until(&mut transfers, &mut host, "stepped twice", str::is_empty);
        be_host_stack::flush();
        assert_eq!(parent_now(note), Some(BlockParent::Block(parent)));
        wait_lists(second, there);
        wait_lists(first, &[]);
    }
}
