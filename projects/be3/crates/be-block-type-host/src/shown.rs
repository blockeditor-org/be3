//! What this device shows of itself in a block's session.

use be_sdk_type_api::{Entries, types::EditorId};
use uuid::Uuid;

/// What each editor of a block shows, by kind, in the order said. The session hears one value of
/// a kind from a device: the last said of those its editors still show.
#[derive(Default)]
pub(crate) struct Shown(Vec<(EditorId, Uuid, Vec<u8>)>);

impl Shown {
    pub(crate) fn say(&mut self, editor: EditorId, kind: Uuid, value: Option<Vec<u8>>) {
        self.0
            .retain(|(from, held, _)| (*from, *held) != (editor, kind));
        self.0.extend(value.map(|value| (editor, kind, value)));
    }

    /// Lets go of what `editor` shows: of which kinds that was.
    pub(crate) fn leave(&mut self, editor: EditorId) -> Vec<Uuid> {
        let left = self.0.extract_if(.., |(from, ..)| *from == editor);
        left.map(|(_, kind, _)| kind).collect()
    }

    pub(crate) fn of(&self, kind: Uuid) -> Option<&Vec<u8>> {
        let last = self.0.iter().rfind(|(_, held, _)| *held == kind)?;
        Some(&last.2)
    }

    pub(crate) fn told(&self) -> Entries {
        let said = self.0.iter();
        said.map(|(_, kind, value)| (*kind, value.clone()))
            .collect()
    }
}
