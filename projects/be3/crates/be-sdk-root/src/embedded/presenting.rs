//! Which of an app's editors present (`editor-state.presents`), which the root shows over the
//! whole window (`Escaping::presented`), kept apart from the app's wire so what closes
//! an editor or stops the app ends its presenting whatever arrives after.

use be_lib_stable_hash::HashSet;
use be_sdk_api::EditorInstanceId;

/// The editors that present, in the order they began, and those closed, whose word no longer
/// counts.
#[derive(Debug, Default)]
pub(crate) struct Presenting {
    order: Vec<EditorInstanceId>,
    /// The editors stopped (`stop`) that have yet to say they no longer present.
    stopped: HashSet<EditorInstanceId>,
    /// The editors the root closed (`Embedded::close_editor`): what they tell the shell after
    /// is not heard, since the app may say it before it handles the close, or a hold may keep
    /// it till after.
    closed: HashSet<EditorInstanceId>,
    /// Whether the app stopped: none of its editors presents from then on.
    failed: bool,
}

impl Presenting {
    /// Takes the editor `editor`'s word that it presents or no longer does: whether it presents,
    /// never for an editor closed or stopped or an app that stopped.
    pub(crate) fn hear(&mut self, editor: EditorInstanceId, presents: bool) -> bool {
        if !presents {
            self.stopped.remove(&editor);
        }
        let presents = presents
            && !self.failed
            && !self.closed.contains(&editor)
            && !self.stopped.contains(&editor);
        match presents {
            true if self.order.contains(&editor) => {}
            true => self.order.push(editor),
            false => self.order.retain(|held| *held != editor),
        }
        presents
    }

    /// Stops the editor `editor` presenting, as Escape or the system back does, until it asks to
    /// anew: whether it presented.
    pub(crate) fn stop(&mut self, editor: EditorInstanceId) -> bool {
        let presented = self.order.contains(&editor);
        if presented {
            self.order.retain(|held| *held != editor);
            self.stopped.insert(editor);
        }
        presented
    }

    /// The editor `editor` opened anew: it asks for the full screen afresh.
    pub(crate) fn forget(&mut self, editor: EditorInstanceId) {
        self.order.retain(|held| *held != editor);
        self.stopped.remove(&editor);
    }

    /// The editor `editor` closed: it presents no more, and nothing it says after is heard.
    pub(crate) fn close(&mut self, editor: EditorInstanceId) {
        self.order.retain(|held| *held != editor);
        self.closed.insert(editor);
    }

    /// The app stopped: none of its editors presents.
    pub(crate) fn fail(&mut self) {
        self.order.clear();
        self.failed = true;
    }

    /// Whether the editor `editor` was closed (`close`).
    pub(crate) fn closed(&self, editor: EditorInstanceId) -> bool {
        self.closed.contains(&editor)
    }

    pub(crate) fn presents(&self, editor: EditorInstanceId) -> bool {
        self.order.contains(&editor)
    }

    pub(crate) fn any(&self) -> bool {
        !self.order.is_empty()
    }

    /// The editor that began presenting last, drawn over the others.
    pub(crate) fn last(&self) -> Option<EditorInstanceId> {
        self.order.last().copied()
    }
}
