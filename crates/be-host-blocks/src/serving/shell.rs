//! What an instance tells the shell that the host keeps of it apart from its screens
//! (`Serving::shell_message`).

use be_sdk_api::{EditorInstanceId, shell_types::ShellMessage};

use super::Serving;

impl Serving {
    /// Keeps what `message` says of `instance` apart from its screens (its dialog, card, pick
    /// and artifact), answering whether that changed what the host shows; hands back any other
    /// message for the host to take.
    pub fn shell_message(
        &mut self,
        instance: EditorInstanceId,
        message: ShellMessage,
    ) -> Result<bool, ShellMessage> {
        let Some(served) = self.blocks.get_mut(&instance) else {
            return Ok(false);
        };
        match message {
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
