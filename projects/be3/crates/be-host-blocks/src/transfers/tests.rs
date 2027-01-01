use be_block_graph::Access;
use be_sdk_api::BlockCommand;

use be_block_content::BlockContent;
use be_type_workspace::FolderContent;

use super::*;

/// A host the transfers must not reach: each is refused before it asks anything of a container.
struct Untouched;

impl TransferHost for Untouched {
    fn block_type_of(&self, _: Uuid) -> Option<Uuid> {
        None
    }

    fn remember_type(&mut self, _: Uuid, _: Uuid) {
        panic!("a refused transfer remembers no type")
    }

    fn show_copy(&mut self, _: Uuid, _: Uuid, _: Uuid) {
        panic!("a refused transfer shows nothing")
    }
}

/// A host that knows each block's type as a command names it, else as the graph lists it.
#[derive(Default)]
struct Typed(std::collections::HashMap<Uuid, Uuid>);

impl TransferHost for Typed {
    fn block_type_of(&self, block: Uuid) -> Option<Uuid> {
        self.0
            .get(&block)
            .copied()
            .or_else(|| be_host_stack::node(block).map(|node| node.content_type))
    }

    fn remember_type(&mut self, block: Uuid, block_type: Uuid) {
        self.0.insert(block, block_type);
    }

    fn show_copy(&mut self, _: Uuid, copy: Uuid, block_type: Uuid) {
        self.0.insert(copy, block_type);
    }
}

/// Makes a listed block named `name` under `parent`, which the account edits, of a type no app
/// here has.
fn block(name: &str, parent: BlockParent) -> Uuid {
    block_of(Uuid::from_u128(0xa), name, parent)
}

thread_local! {
    /// The blocks the test made, asked for (`ask`).
    static MADE: std::cell::RefCell<Vec<be_host_stack::Query>> = Default::default();
}

/// Asks for the blocks the test made, as whatever shows them would: one nothing asks for leaves
/// the graph once it is made.
fn ask() {
    be_host_stack::want(be_host_stack::Owner::Host, MADE.with_borrow(Vec::clone));
}

/// Makes a listed block of `content_type` as `block` does.
fn block_of(content_type: Uuid, name: &str, parent: BlockParent) -> Uuid {
    made_of(content_type, name, parent, None)
}

fn made_of(
    content_type: Uuid,
    name: &str,
    parent: BlockParent,
    content: Option<be_lib_parts::WrittenContent>,
) -> Uuid {
    let block = Uuid::new_v4();
    MADE.with_borrow_mut(|made| made.push(be_host_stack::Query::Block(block)));
    ask();
    be_host_stack::create(
        block,
        content_type,
        parent,
        be_block_content::BlockMetadata::named(name),
        content,
        false,
    );
    be_host_stack::wait_until("the block is listed, editable", |_| {
        be_host_stack::access(block).can_edit().then_some(())
    });
    block
}

/// Makes a folder at the root whose content the stack keeps open.
fn folder(name: &str) -> Uuid {
    let folder = block_of(FolderContent::CONTENT_TYPE, name, BlockParent::Root);
    be_host_stack::hold(folder, FolderContent::CONTENT_TYPE);
    folder
}

/// A folder as a newer build writes it: with something more that must be understood.
#[derive(Clone, Debug, Default, be_block_model::Model, PartialEq)]
#[schema(unfrozen)]
struct NewerFolder {
    entries: be_block_model::List<be_type_workspace::FolderEntry>,
    #[schema(critical)]
    sorted: bool,
}

impl be_block_content::Root for NewerFolder {
    const CONTENT_TYPE: Uuid = FolderContent::CONTENT_TYPE;
}

/// Makes a folder at the root that a newer build wrote, listing `block`.
fn newer_folder(name: &str, block: Uuid) -> Uuid {
    use be_block_model::{Anchor, BlockRef, Document, ObjectId};
    let mut content = Document::new(&NewerFolder {
        sorted: true,
        ..NewerFolder::default()
    });
    let entry = be_type_workspace::FolderEntry {
        block: BlockRef(block),
    };
    let (_, listing) = NewerFolder::ENTRIES.insert(ObjectId::ROOT, Anchor::End, &entry);
    content.apply(&listing.into());
    let content = be_lib_parts::WrittenContent::whole(content.to_bytes());
    let folder = made_of(
        FolderContent::CONTENT_TYPE,
        name,
        BlockParent::Root,
        Some(content),
    );
    be_host_stack::hold(folder, FolderContent::CONTENT_TYPE);
    folder
}

/// Makes a presentation, which keeps steps to undo, as `folder` does, and waits until this device
/// has its session's lease: the replica that joins a session starts with no steps. Opened once
/// the server has it, as until then it opens in a session of its own, whose lease it has.
fn presentation(name: &str) -> Uuid {
    let content_type = be_type_presentation::PresentationContent::CONTENT_TYPE;
    let presentation = block_of(content_type, name, BlockParent::Root);
    be_host_stack::flush();
    be_host_stack::hold(presentation, content_type);
    be_host_stack::wait_until("joined the presentation's session", |held| {
        held.holding.contains(&presentation).then_some(())
    });
    presentation
}

/// Puts in place an app that says of the type of folders what `be-app-workspace` does, which the
/// transfers ask before they reorder.
fn folders_reorder() -> be_host_staged::InstalledForTesting {
    says_of_children(
        FolderContent::CONTENT_TYPE,
        r#"{"add": true, "delete": true, "reorder": true}"#,
    )
}

/// Puts in place an app whose manifest says `children` of `block_type`'s.
fn says_of_children(block_type: Uuid, children: &str) -> be_host_staged::InstalledForTesting {
    be_host_staged::install_for_testing(&[(
        "container.json",
        &format!(
            r#"{{"id": "test.container", "name": "Container", "version": "0.1.0",
                "entry_point": "container.wasm", "block_types": {{"container": {{"id": "{block_type}",
                    "display_name": "Container", "icon": "\ue0cc", "color": [0, 0, 0],
                    "children": {children}, "module": "container_types.wasm"}}}}}}"#
        ),
    )])
}

const NOTE: Uuid = be_type_text::TextContent::CONTENT_TYPE;

/// Makes a note that `folder` lists.
fn note_in(folder: Uuid, transfers: &mut Transfers, host: &mut Typed) -> Uuid {
    let note = block_of(NOTE, "Note", BlockParent::Root);
    transfers.queue_move(
        host,
        Change::own(),
        note,
        NOTE,
        SidebarDragSource::Root,
        folder,
        false,
    );
    step_until(transfers, host, "put the note in the folder", str::is_empty);
    wait_listed(folder, note, true);
    note
}

/// Steps `transfers` until `done` of the stages under way.
fn step_until(
    transfers: &mut Transfers,
    host: &mut Typed,
    what: &str,
    done: impl Fn(&str) -> bool,
) {
    let mut stages = transfers.stages();
    while !done(&stages) {
        assert!(
            !transfers.is_empty(),
            "never {what}: {:?}",
            be_host_base::notices::shown()
        );
        be_host_stack::wait_until(what, |_| answered(transfers).then_some(()));
        transfers.step(host);
        stages = transfers.stages();
    }
}

/// Whether all it asked of containers' types is answered.
fn answered(transfers: &Transfers) -> bool {
    let copies = transfers.copies.iter().all(|copy| match &copy.stage {
        CopyStage::Replacing { answer, .. } => answer.answer().is_some(),
        CopyStage::Copying(copied) => copied.answer().is_some(),
        CopyStage::Asked => true,
    });
    let moves = transfers
        .transfers
        .iter()
        .all(|transfer| match &transfer.stage {
            TransferStage::Adding(answer) | TransferStage::Taking(answer) => {
                answer.answer().is_some()
            }
            TransferStage::Add | TransferStage::Take => true,
        });
    let reorders = transfers.reorders.iter().all(|reorder| {
        let answer = reorder.answer.as_ref();
        answer.is_none_or(|answer| answer.answer().is_some())
    });
    let steps = transfers.steps.iter().all(|step| match &step.stage {
        StepStage::Asked(stepped) => stepped.answer().is_some(),
        StepStage::Adding(answer) | StepStage::Taking(answer) | StepStage::Returning(answer) => {
            answer.answer().is_some()
        }
        StepStage::Held | StepStage::Check | StepStage::Take => true,
    });
    copies && moves && reorders && steps
}

/// Takes `moved` back (`undone`), or makes it again, as an undo or a redo that comes to it does.
fn step_whole(moved: &BlockMove, undone: bool, transfers: &mut Transfers, host: &mut Typed) {
    transfers.steps.push(PendingStep {
        container: moved.to.expect("it goes somewhere"),
        undone,
        moved: Some(moved.clone()),
        group: None,
        stage: StepStage::Check,
        stalled_since: None,
    });
    step_until(transfers, host, "stepped it", str::is_empty);
}

/// Undoes, or does again, the last step of `container` as an editor asks for it.
fn step_back(container: Uuid, redo: bool, transfers: &mut Transfers, host: &mut Typed) {
    let command = match redo {
        false => BlockCommand::Undo,
        true => BlockCommand::Redo,
    };
    transfers.queue(host, None, container, command);
    step_until(transfers, host, "stepped", str::is_empty);
}

const EDITOR: Option<Asker> = Some(Asker::Editor(7, 3));

/// A move of a note from `from` to `to`, by the id `change`.
fn moving(change: Uuid, from: Uuid, to: Uuid) -> BlockCommand {
    BlockCommand::Move {
        change,
        block_type: NOTE,
        source: be_host_stack::app_graph::location_of(BlockParent::Block(from), None),
        destination: to,
        is_reference: false,
    }
}

/// Asks to take `changes` back (`undone`), or make them again, for `asker`: what it answered.
fn ask_to_step(
    changes: &[Uuid],
    undone: bool,
    asker: Option<Asker>,
    transfers: &mut Transfers,
    host: &mut Typed,
) -> std::sync::Arc<std::sync::OnceLock<Stepped>> {
    let answer = std::sync::Arc::<std::sync::OnceLock<_>>::default();
    let told = answer.clone();
    let step = Changes::Step {
        changes: changes.to_vec(),
        undone,
        reply: Box::new(move |stepped| told.set(stepped).expect("answered once")),
    };
    transfers.hear(host, asker, step);
    answer
}

/// Takes `changes` back (`undone`), or makes them again, for `asker`: how that went.
fn step_changes(
    changes: &[Uuid],
    undone: bool,
    asker: Option<Asker>,
    transfers: &mut Transfers,
    host: &mut Typed,
) -> Stepped {
    let answer = ask_to_step(changes, undone, asker, transfers, host);
    step_until(transfers, host, "stepped them", str::is_empty);
    *answer.get().expect("it answered")
}

/// A placement, by the id `change`, of `block_type` in `parent`, or of a link to it (`linked`).
fn placing(change: Uuid, block_type: Uuid, parent: BlockParent, linked: bool) -> BlockCommand {
    BlockCommand::Place {
        change,
        block_type,
        parent: be_host_stack::app_graph::location_of(parent, None),
        linked,
    }
}

/// A delete, by the id `change`, of a block of `block_type` from `source`.
fn deleting(change: Uuid, block_type: Uuid, source: BlockParent) -> BlockCommand {
    BlockCommand::Delete {
        change,
        block_type,
        source: be_host_stack::app_graph::location_of(source, None),
    }
}

/// Puts a child of `parent` that is after `from` after `after`, by the id `change`.
fn reordering(change: Uuid, parent: Uuid, from: Option<Uuid>, after: Option<Uuid>) -> BlockCommand {
    BlockCommand::Reorder {
        change,
        parent,
        from,
        after,
    }
}

/// Waits until the content of `container` lists `blocks`, in order.
fn wait_lists(container: Uuid, blocks: &[Uuid]) {
    be_host_stack::wait_until("the container lists what it holds, in order", |shared| {
        let node = shared.graph.get(container)?;
        (node.contents() == blocks).then_some(())
    });
}

fn parent_now(block: Uuid) -> Option<BlockParent> {
    be_host_stack::node(block).and_then(|node| node.parent)
}

/// Waits until the content of `container` lists `block`, or does not.
fn wait_listed(container: Uuid, block: Uuid, listed: bool) {
    be_host_stack::wait_until("the container lists what it holds", |shared| {
        let node = shared.graph.get(container)?;
        (node.contents().contains(&block) == listed).then_some(())
    });
}

fn refused(text: &str) -> bool {
    be_host_base::notices::shown()
        .iter()
        .any(|notice| notice.refusal && notice.message.contains(text))
}

mod a_block_goes_into_nothing_that_lies_in_it;
mod a_block_moved_into_a_folder_a_newer_build_wrote_stays_where_it_was;
mod a_block_moved_out_of_a_folder_a_newer_build_wrote_stays_in_it;
mod a_block_moved_within_its_folder_stays_in_it;
mod a_block_out_of_a_folder_that_cannot_be_read_goes_on_and_says_so;
mod a_block_placed_before_the_graph_lists_it_is_checked_once_it_does;
mod a_block_placed_twice_in_a_row_ends_only_where_it_was_placed_last;
mod a_copy_goes_to_the_trash_when_its_container_refuses_it;
mod a_copy_moved_on_is_not_deleted_by_an_undo;
mod a_deleted_or_placed_block_goes_back_where_it_was;
mod a_move_its_source_refuses_leaves_the_block_where_it_was;
mod a_move_of_several_blocks_is_taken_back_whole;
mod a_move_one_of_whose_blocks_went_on_is_not_taken_back;
mod a_move_out_of_a_container_in_a_checkout_is_taken_back;
mod a_move_out_of_a_deleted_container_is_not_taken_back;
mod a_move_stopped_after_any_of_its_steps_leaves_the_block_in_a_folder;
mod a_move_whose_answer_never_comes_undoes_nothing;
mod a_placement_that_waits_too_long_for_its_block_is_dropped;
mod a_queued_move_is_checked_again_when_it_runs;
mod a_refused_move_leaves_the_link_its_destination_had;
mod a_reorder_waits_for_the_block_it_goes_after_to_arrive;
mod a_second_undo_waits_for_the_move_before_it;
mod a_slide_out_of_a_presentation_is_taken_back_into_its_place;
mod a_transfer_that_moves_a_block_the_account_may_not_edit_is_refused;
mod a_transfer_the_account_may_not_make_is_refused_up_front;
mod an_editor_hears_whether_what_it_asked_for_was_made;
mod an_undo_waiting_on_what_cannot_be_reached_may_go_later;
mod another_unfiled_than_the_accounts_own_is_not_its_own_to_edit;
mod changes_an_editor_made_together_are_taken_back_together;
mod changes_of_which_one_went_on_are_not_taken_back;
mod changes_wait_for_those_before_them;
mod files_deleted_together_come_back_in_order;
mod moves_of_one_block_run_one_after_another;
mod no_more_than_so_many_transfers_wait_for_their_blocks;
mod one_undo_takes_a_whole_move_back;
mod restore_does_not_put_a_block_back_into_a_container_the_account_may_only_view;
mod restore_puts_a_block_back_only_where_the_account_may_edit;
mod undoing_a_move_leaves_a_block_that_went_elsewhere_since;
mod undoing_a_move_out_of_what_is_locked_since_leaves_the_block_where_it_went;
mod unlinking_a_table_gives_a_table_of_its_own;
mod what_cannot_ask_a_containers_type_gives_up_after_a_while;
mod what_is_under_way_is_forgotten_for_another_account;
mod what_nothing_shows_is_taken_out_of_the_folder_it_was_in;
