use std::collections::VecDeque;

use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::{Editor, OwnHistory, Stepped};
use uuid::Uuid;

/// How many acts are kept: the oldest go.
pub(crate) const MAX_ACTS: usize = 100;

/// What the person did to the files in this pane, which the pane's undo takes back: exactly
/// that, and nothing done elsewhere. It lasts while the pane is open. Each act is the changes it
/// asked the host for, by the ids the host takes them back by (`EditorHost::step_changes`).
#[derive(Clone, Copy)]
pub(crate) struct History {
    editor: Editor,
    acts: Signal<Acts>,
    pub(crate) can_undo: Memo<bool>,
    pub(crate) can_redo: Memo<bool>,
}

#[derive(Default)]
struct Acts {
    acts: VecDeque<Vec<Uuid>>,
    /// How many of them, from the first, are not taken back, or are to be made again.
    done: usize,
    /// The host has yet to answer a step; `waiting` are asked for after it.
    stepping: bool,
    waiting: VecDeque<bool>,
}

impl History {
    pub(crate) fn new(editor: Editor) -> Self {
        let acts = create_signal(Acts::default());
        let history = Self {
            editor,
            acts,
            can_undo: create_memo(move || acts.with(|acts| acts.done > 0)),
            can_redo: create_memo(move || acts.with(|acts| acts.done < acts.acts.len())),
        };
        editor.keep_history(OwnHistory {
            can_undo: history.can_undo,
            can_redo: history.can_redo,
            step: Callback::new(move |redo| history.step(redo)),
        });
        history
    }

    /// Keeps `changes`, asked for at once, as one act.
    pub(crate) fn changed(&self, changes: Vec<Uuid>) {
        if changes.is_empty() {
            return;
        }
        self.acts.update(|acts| {
            // Those pressed before it, still waiting, were not to take this back.
            acts.waiting.clear();
            acts.acts.truncate(acts.done);
            acts.acts.push_back(changes);
            if acts.acts.len() > MAX_ACTS {
                acts.acts.pop_front();
            }
            acts.done = acts.acts.len();
        });
    }

    pub(crate) fn step(&self, redo: bool) {
        if self.acts.with_untracked(|acts| acts.stepping) {
            self.acts.update(|acts| acts.waiting.push_back(redo));
            return;
        }
        let act = self.acts.with_untracked(|acts| {
            let at = match redo {
                true => acts.done,
                false => acts.done.checked_sub(1)?,
            };
            acts.acts.get(at).cloned()
        });
        let Some(act) = act else {
            return;
        };
        // As it will be, so an act made before the host answers follows on it.
        self.acts.update(|acts| {
            acts.stepping = true;
            match redo {
                true => acts.done += 1,
                false => acts.done -= 1,
            }
        });
        let history = *self;
        let asked = self.editor.host().step_changes(&act, !redo);
        let _ = self
            .editor
            .then(asked, move |stepped| history.stepped(&act, redo, stepped));
    }

    /// The host answered a step of `act`: one refused for good is let go of, and one that may go
    /// later stands as it did, unless something else was done since.
    fn stepped(&self, act: &[Uuid], redo: bool, stepped: Stepped) {
        self.acts.update(|acts| {
            acts.stepping = false;
            if stepped == Stepped::Later {
                // What was pressed after it would be told the same.
                acts.waiting.clear();
            }
            let at = acts.acts.iter().position(|kept| kept == act);
            let Some(at) = at.filter(|_| stepped != Stepped::Made) else {
                return;
            };
            let next = match redo {
                true => at + 1 == acts.done,
                false => at == acts.done,
            };
            if stepped == Stepped::Later && next {
                acts.done = at + usize::from(!redo);
                return;
            }
            acts.acts.remove(at);
            acts.done -= usize::from(at < acts.done);
        });
        let next = self.acts.update(|acts| acts.waiting.pop_front());
        if let Some(redo) = next {
            self.step(redo);
        }
    }
}
