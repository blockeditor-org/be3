//! What an instance tells the shell, apart from its screens (`Serving::shell_message`).

use be_sdk_api::{
    EditorInstanceId, MenuEntry,
    shell_types::{DragStart, MenuSet, ShellMessage},
};
use uuid::Uuid;

use super::{Focus, ServedEvent, Serving, ServingHost};

impl Serving {
    /// Takes what `message` says of `instance` apart from its screens: keeps its menus, dialog,
    /// card, pick and artifact, and hands the host what it did (`ServingHost`), answering
    /// whether that changed what the host shows; hands back a message about its screens for
    /// the host to take.
    pub fn shell_message(
        &mut self,
        host: &impl ServingHost,
        instance: EditorInstanceId,
        message: ShellMessage,
    ) -> Result<bool, ShellMessage> {
        let Some(served) = self.blocks.get_mut(&instance) else {
            return Ok(false);
        };
        match message {
            ShellMessage::Details => host.emit(&self.app_id, instance, ServedEvent::Details),
            ShellMessage::Menu(MenuSet { view, items }) => match MenuEntry::nest(items.clone()) {
                Ok(menu) => {
                    match menu.is_empty() {
                        true => served.state.menus.remove(&view),
                        false => served.state.menus.insert(view, menu),
                    };
                    host.emit(&self.app_id, instance, ServedEvent::Menu { view, items });
                }
                Err(_) => return Ok(false),
            },
            ShellMessage::Copy(clip) => {
                host.copy(&self.app_id, instance, clip);
                return Ok(false);
            }
            ShellMessage::Paste => {
                host.paste(&self.app_id, instance);
                return Ok(false);
            }
            ShellMessage::DragBlock(DragStart {
                block_id,
                block_type,
            }) => host.emit(
                &self.app_id,
                instance,
                ServedEvent::BlockDrag {
                    block_id: Uuid::from_bytes(block_id),
                    block_type: Uuid::from_bytes(block_type),
                },
            ),
            ShellMessage::LeaveFrame => host.emit(&self.app_id, instance, ServedEvent::Leaving),
            ShellMessage::ReportFailure(message) => {
                host.report_failure(message);
                return Ok(false);
            }
            ShellMessage::ChangeView(change) => {
                host.emit(&self.app_id, instance, ServedEvent::ViewChange(change))
            }
            ShellMessage::Focused(focus) => {
                let focus = Focus {
                    block: focus.block_id.map(|block_id| {
                        (
                            Uuid::from_bytes(block_id),
                            Uuid::from_bytes(focus.block_type),
                        )
                    }),
                    editor: focus.editor.map(Uuid::from_bytes),
                    via: focus.via.into_iter().map(Uuid::from_bytes).collect(),
                };
                host.emit(&self.app_id, instance, ServedEvent::Focused(focus));
            }
            ShellMessage::DismissChild(child) => {
                host.emit(&self.app_id, instance, ServedEvent::ChildDismissed(child))
            }
            ShellMessage::CloseChild(child) => {
                host.emit(&self.app_id, instance, ServedEvent::ChildClosed(child))
            }
            ShellMessage::CommitChild(creation) => host.emit(
                &self.app_id,
                instance,
                ServedEvent::ChildCommitted(creation),
            ),
            ShellMessage::HandlesDismiss(handles) => {
                let changed = served.state.dialog.handles_dismiss != handles;
                served.state.dialog.handles_dismiss = handles;
                return Ok(changed);
            }
            ShellMessage::CloseDialog(answer) => {
                if served.state.dialog.answer.is_some() {
                    return Ok(false);
                }
                served.state.dialog.answer = Some(answer);
            }
            ShellMessage::Present(presenting) => {
                let changed = served.state.presenting != presenting;
                served.state.presenting = presenting;
                return Ok(changed);
            }
            ShellMessage::ShowCard(card) => {
                if served.state.card == card {
                    return Ok(false);
                }
                served.state.card = card;
            }
            ShellMessage::Picked(pick) => {
                if served.state.picked.is_some() {
                    return Ok(false);
                }
                served.state.picked = Some(pick);
            }
            ShellMessage::ArtifactDescribed(description) => {
                served.state.artifact.description = Some(description);
            }
            ShellMessage::ArtifactFailed(failure) => {
                served.state.artifact.failure = failure;
            }
            ShellMessage::ArtifactEdited(data) => {
                let changed = served.state.artifact.draft.as_ref() != Some(&data);
                served.state.artifact.draft = Some(data);
                return Ok(changed);
            }
            message => return Err(message),
        }
        Ok(true)
    }
}
