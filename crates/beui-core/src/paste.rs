//! Paste listeners. A paste travels the focus path as a key does (guides/beui_keyboard.md):
//! from the focused node outward, the nearest listener that takes the clip's format hears it,
//! so a collection takes pastes for whichever of its items has the focus, and any control
//! can be wrapped in one.

use std::cell::RefCell;
use std::rc::{Rc, Weak};

use beui_tree::callback::Callback;
use beui_types::clipboard::formats;
use beui_types::{ClipItem, NodeId, NodeRef};

use crate::document::Document;
use crate::focus::focus_of;

/// What one listener takes: the formats it accepts, preferred first, while the focus is on
/// `node` or inside it.
pub struct PasteListener {
    pub node: NodeRef,
    pub formats: RefCell<Vec<String>>,
    pub on_paste: Callback<ClipItem>,
}

#[derive(Default)]
pub struct PasteListeners {
    listeners: RefCell<Vec<Weak<PasteListener>>>,
}

impl PasteListeners {
    pub fn listen(&self, listener: Weak<PasteListener>) {
        self.listeners.borrow_mut().push(listener);
    }

    fn live(&self) -> Vec<Rc<PasteListener>> {
        let mut listeners = self.listeners.borrow_mut();
        listeners.retain(|listener| listener.strong_count() > 0);
        listeners.iter().filter_map(Weak::upgrade).collect()
    }
}

impl Document {
    /// The listeners on the focus path, nearest the focus first; of two on one node, the one
    /// made later (inner, as a component's own) first.
    fn paste_path(&self) -> Vec<Rc<PasteListener>> {
        let Some(focused) = self.focused else {
            return Vec::new();
        };
        let listeners = self.pastes.live();
        if listeners.is_empty() {
            return Vec::new();
        }
        let mut path = Vec::new();
        let mut at: Option<NodeId> = Some(focused);
        while let Some(node) = at {
            path.extend(
                listeners
                    .iter()
                    .rev()
                    .filter(|listener| listener.node.try_get() == Some(node))
                    .cloned(),
            );
            at = self.arena.parent(node);
        }
        path
    }

    /// The formats a paste may bring the focus, preferred first: those of the listeners on
    /// its path, nearest first, or plain text for a focus that only takes typed text.
    pub fn paste_formats(&self) -> Vec<String> {
        let mut taken: Vec<String> = Vec::new();
        for listener in self.paste_path() {
            for format in listener.formats.borrow().iter() {
                if !taken.contains(format) {
                    taken.push(format.clone());
                }
            }
        }
        if taken.is_empty() && self.focus_hears_text() {
            taken.push(formats::TEXT.to_owned());
        }
        taken
    }

    /// Gives `pasted` to the nearest listener on the focus path that takes its format, else,
    /// as typing, to a focus that takes text.
    pub fn paste_focused(&mut self, pasted: ClipItem) {
        let listener = self.paste_path().into_iter().find(|listener| {
            listener.formats.borrow().contains(&pasted.format) && !listener.on_paste.is_empty()
        });
        match listener {
            Some(listener) => listener.on_paste.call(pasted),
            None => {
                if let Some(text) = pasted.as_text() {
                    self.text_focused(&text);
                }
            }
        }
    }

    fn focus_hears_text(&self) -> bool {
        self.focused
            .and_then(|focused| focus_of(self.arena.get(focused)))
            .is_some_and(|focus| !focus.on_text.is_empty())
    }
}
