use std::cell::{Cell, RefCell};
use std::collections::{HashMap, VecDeque};
use std::rc::{Rc, Weak};

use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::moving::{Done, take_back};
use be_sdk_beui::{Editor, EditorExt, OwnHistory, Stepped};
use uuid::Uuid;

/// How many acts are kept: the oldest go.
pub(crate) const MAX_ACTS: usize = 100;

/// What the person did to the files in the pages of one view, which undo takes back in any of them:
/// exactly that, and nothing done elsewhere. It lasts while one of them is open, as long as the host
/// remembers it. Each act is the changes it asked the host for, by the ids the host takes them back
/// by (`Editor::step_changes`).
#[derive(Clone, Copy)]
pub(crate) struct History {
    editor: Editor,
    acts: Signal<Acts>,
    /// Whether the step the host has yet to answer was asked by this editor.
    asked: Stored<Cell<bool>>,
    pub(crate) can_undo: Memo<bool>,
    pub(crate) can_redo: Memo<bool>,
}

/// The acts of one view, which none of its editors owns.
struct Kept {
    acts: Signal<Acts>,
    _scope: SharedScope,
}

impl Kept {
    /// Those of the view `editor` is shown through.
    fn of(editor: Editor) -> Rc<Self> {
        thread_local! {
            static VIEWS: RefCell<HashMap<Uuid, Weak<Kept>>> = RefCell::default();
        }
        VIEWS.with_borrow_mut(|views| {
            views.retain(|_, kept| kept.strong_count() > 0);
            let view = editor.view_block();
            let held = view.and_then(|view| views.get(&view)?.upgrade());
            held.unwrap_or_else(|| {
                let scope = SharedScope::new();
                let kept = Rc::new(Self {
                    acts: scope.run(|| create_signal(Acts::default())),
                    _scope: scope,
                });
                if let Some(view) = view {
                    views.insert(view, Rc::downgrade(&kept));
                }
                kept
            })
        })
    }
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
        let kept = Kept::of(editor);
        let acts = kept.acts;
        let asked = store(Cell::new(false));
        let history = Self {
            editor,
            acts,
            asked,
            can_undo: create_memo(move || acts.with(|acts| acts.done > 0)),
            can_redo: create_memo(move || acts.with(|acts| acts.done < acts.acts.len())),
        };
        // Closed before the host answered: the others step on.
        on_cleanup(move || {
            if asked.try_value().is_some_and(|asked| asked.get()) {
                kept.acts.update(|acts| {
                    acts.stepping = false;
                    acts.waiting.clear();
                });
            }
        });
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

    /// Keeps what was done as one act, and says what it was with Undo beside it.
    pub(crate) fn did(&self, done: Done) {
        let (history, act) = (*self, done.changes.clone());
        self.changed(done.changes.clone());
        done.tell(self.editor, move || history.take_back(&act));
    }

    /// Takes `act` back, unless it was already: as the last one a step does, and another on its own,
    /// with what was done after it left.
    fn take_back(&self, act: &[Uuid]) {
        // The pages it was done in are closed.
        if !self.acts.is_alive() {
            return take_back(self.editor, act);
        }
        let (at, last) = self.acts.with_untracked(|acts| {
            let at = acts.acts.iter().position(|kept| kept == act);
            (at.filter(|at| *at < acts.done), acts.done.checked_sub(1))
        });
        match at {
            None => {}
            at if at == last => self.step(false),
            Some(at) => {
                self.acts.update(|acts| {
                    acts.acts.remove(at);
                    acts.done -= 1;
                });
                take_back(self.editor, act);
            }
        }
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
        self.asked.value().set(true);
        let asked = self.editor.step_changes(&act, !redo);
        let _ = self
            .editor
            .then(asked, move |stepped| history.stepped(&act, redo, stepped));
    }

    /// The host answered a step of `act`: one refused for good is let go of, and one that may go
    /// later stands as it did, unless something else was done since.
    fn stepped(&self, act: &[Uuid], redo: bool, stepped: Stepped) {
        self.asked.value().set(false);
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
