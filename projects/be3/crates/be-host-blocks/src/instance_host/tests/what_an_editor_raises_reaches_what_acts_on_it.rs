use super::*;

/// What acting on an editor's raises did, in order.
#[derive(Default)]
struct Targets {
    did: Vec<String>,
    shells: bool,
}

impl RaisedTargets for Targets {
    fn show_block(&mut self, from: Option<(u64, u64)>, request: be_sdk_api::blocks::OpenRequest) {
        let block = request.block_id;
        self.did.push(format!("show {block} from {from:?}"));
    }

    fn show_dialog(
        &mut self,
        from: Option<u64>,
        block: Uuid,
        dialog: be_sdk_api::ShellDialog,
    ) -> bool {
        self.did
            .push(format!("dialog {dialog:?} {block} from {from:?}"));
        self.shells
    }

    fn show_history(&mut self, from: Option<u64>, block: Uuid, _: Option<[u8; 32]>) -> bool {
        self.did.push(format!("history {block} from {from:?}"));
        self.shells
    }

    fn leave(&mut self, block: Uuid) {
        self.did.push(format!("leave {block}"));
    }

    fn discard_unsent(&mut self, block: Uuid) {
        self.did.push(format!("discard unsent {block}"));
    }

    fn watch_artifacts(&mut self, from: (u64, u64), blocks: Vec<Uuid>) {
        self.did.push(format!("watch {blocks:?} from {from:?}"));
    }

    fn artifact_outcome(&mut self, from: (u64, u64), outcome: Result<(), String>) {
        self.did.push(format!("outcome {outcome:?} from {from:?}"));
    }

    fn artifact(&mut self, block: Uuid, action: be_sdk_api::ArtifactAction) {
        self.did.push(format!("artifact {block} {action:?}"));
    }

    fn keep_hosting(&mut self, block: Uuid, keep: bool) {
        self.did.push(format!("keep hosting {block} {keep}"));
    }

    fn block_of(&self, editor: (u64, u64)) -> Option<Uuid> {
        match editor {
            (7, 3) => Some(Uuid::from_u128(1)),
            (7, 1) => Some(Uuid::from_u128(9)),
            _ => None,
        }
    }

    fn transfer(&mut self, from: Option<(u64, u64)>, block: Uuid, command: BlockCommand) {
        self.did
            .push(format!("transfer {block} {command:?} from {from:?}"));
    }

    fn changes(&mut self, _: Option<(u64, u64)>, _: crate::transfers::Changes) {
        self.did.push("changes".to_owned());
    }

    fn ask_to_close(&mut self, editor: (u64, u64)) -> bool {
        self.did.push(format!("ask to close {editor:?}"));
        true
    }

    fn is_shell(&self, editor: (u64, u64)) -> bool {
        editor == (7, 1)
    }

    fn close_session(&mut self) {
        self.did.push("close the session".to_owned());
    }

    fn close_placed(&mut self, from: (u64, u64), block: Uuid) -> bool {
        self.did.push(format!("close {block} from {from:?}"));
        true
    }
}

fn command(block: Uuid, command: BlockCommand) -> ServedEvent {
    ServedEvent::Command { block, command }
}

/// A block an editor opens goes to the routing from it; a share or history dialog to the shell,
/// tried in the asker's app first; leaving, and an editor closing itself, to the person;
/// discarding what cannot be sent of a block to what keeps it; a
/// transfer of a block between containers, whichever block, and an undo or redo, which may come
/// to one, to the stack's transfers; and what the instance does not
/// act on yet goes nowhere.
#[test]
fn what_an_editor_raises_reaches_what_acts_on_it() {
    let block = Uuid::from_u128(1);
    let from = Some((7, 3));
    let mut targets = Targets {
        shells: true,
        ..Targets::default()
    };
    let open = be_sdk_api::blocks::OpenRequest {
        block_id: block,
        block_type: Uuid::nil(),
        via: None,
        editor: None,
        at: None,
        keyboard: false,
    };
    act(from, ServedEvent::OpenBlock(open), &mut targets);
    act(from, command(block, BlockCommand::Share), &mut targets);
    act(
        from,
        command(block, BlockCommand::History(None)),
        &mut targets,
    );
    act(from, command(block, BlockCommand::Leave), &mut targets);
    act(
        from,
        command(block, BlockCommand::DiscardUnsent),
        &mut targets,
    );
    act(from, ServedEvent::ArtifactWatch(vec![block]), &mut targets);
    act(None, ServedEvent::ArtifactWatch(vec![block]), &mut targets);
    act(from, ServedEvent::ArtifactOutcome(Ok(())), &mut targets);
    act(
        from,
        command(
            block,
            BlockCommand::Artifact {
                action: be_sdk_api::ArtifactAction::Regenerate,
            },
        ),
        &mut targets,
    );
    act(
        from,
        command(block, BlockCommand::KeepHosting(true)),
        &mut targets,
    );
    act(
        from,
        command(Uuid::from_u128(2), BlockCommand::KeepHosting(true)),
        &mut targets,
    );
    act(
        from,
        command(block, BlockCommand::CloseEditor),
        &mut targets,
    );
    act(
        from,
        command(Uuid::from_u128(2), BlockCommand::CloseEditor),
        &mut targets,
    );
    act(
        Some((7, 1)),
        command(Uuid::from_u128(9), BlockCommand::CloseEditor),
        &mut targets,
    );
    act(
        from,
        command(
            Uuid::from_u128(2),
            BlockCommand::Restore {
                change: Uuid::nil(),
            },
        ),
        &mut targets,
    );
    act(
        None,
        command(
            block,
            BlockCommand::Reorder {
                change: Uuid::from_bytes([4; 16]),
                parent: Uuid::from_bytes([3; 16]),
                from: None,
                after: None,
            },
        ),
        &mut targets,
    );
    act(None, command(block, BlockCommand::Undo), &mut targets);

    assert_eq!(
        targets.did,
        [
            format!("show {block} from Some((7, 3))"),
            format!("dialog Share {block} from Some(7)"),
            format!("history {block} from Some(7)"),
            format!("leave {block}"),
            format!("discard unsent {block}"),
            format!("watch [{block}] from (7, 3)"),
            "outcome Ok(()) from (7, 3)".to_owned(),
            format!("artifact {block} Regenerate"),
            format!("keep hosting {block} true"),
            "ask to close (7, 3)".to_owned(),
            format!("close {} from (7, 3)", Uuid::from_u128(2)),
            "close the session".to_owned(),
            format!(
                "transfer {} Restore {{ change: {:?} }} from Some((7, 3))",
                Uuid::from_u128(2),
                Uuid::nil()
            ),
            format!(
                "transfer {block} Reorder {{ change: {:?}, parent: {:?}, from: None, after: None }} \
                 from None",
                Uuid::from_bytes([4; 16]),
                Uuid::from_bytes([3; 16])
            ),
            format!("transfer {block} Undo from None"),
        ],
        "keeping hosting another's block does nothing"
    );
}
