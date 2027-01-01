//! Paste listeners. A paste travels the focus path as a key does (projects/be3/guides/beui_keyboard.md):
//! from the focused node outward, the nearest listener that takes the clip's format hears it,
//! so a collection takes pastes for whichever of its items has the focus, and any control
//! can be wrapped in one. A focus that types (`ime` and `on_text`: a text field) is the
//! nearest listener for plain text, so a field inside a listener for text keeps its paste;
//! one with `on_text` alone (a list's typeahead) gets text only that no listener takes.

use be_lib_stable_hash::HashMap;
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

/// One that takes a paste on the focus path.
enum Taker {
    /// A focus that types, for plain text.
    Typing,
    Listener(Rc<PasteListener>),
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
    /// made later (inner, as a component's own) first. Indexed by node once, then the path
    /// walked once: O(listeners + depth).
    fn paste_path(&self) -> Vec<Rc<PasteListener>> {
        let Some(focused) = self.input.focused else {
            return Vec::new();
        };
        let listeners = self.pastes.live();
        if listeners.is_empty() {
            return Vec::new();
        }
        let mut at_node: HashMap<NodeId, Vec<Rc<PasteListener>>> = HashMap::default();
        for listener in listeners.into_iter().rev() {
            if let Some(node) = listener.node.try_get() {
                at_node.entry(node).or_default().push(listener);
            }
        }
        let mut path = Vec::new();
        let mut at: Option<NodeId> = Some(focused);
        while let Some(node) = at {
            if let Some(here) = at_node.remove(&node) {
                path.extend(here);
            }
            if at_node.is_empty() {
                break;
            }
            at = self.arena.parent(node);
        }
        path
    }

    /// Who on the focus path takes a paste, nearest first: the focused node's own listeners
    /// (a field's preferred formats), then the focus itself for plain text if it types (a text
    /// field), then the listeners around it.
    fn paste_takers(&self) -> Vec<Taker> {
        let focused = self.input.focused;
        let path = self.paste_path();
        let own = path
            .iter()
            .take_while(|listener| listener.node.try_get() == focused)
            .count();
        let mut takers: Vec<Taker> = Vec::with_capacity(path.len() + 1);
        let mut path = path.into_iter();
        takers.extend(path.by_ref().take(own).map(Taker::Listener));
        if self.focus_types() {
            takers.push(Taker::Typing);
        }
        takers.extend(path.map(Taker::Listener));
        takers
    }

    /// The formats a paste may bring the focus, preferred first, from its takers
    /// (`paste_takers`); or plain text for a focus that only takes typed text.
    pub(crate) fn paste_formats(&self) -> Vec<String> {
        let mut taken: Vec<String> = Vec::new();
        let mut add = |format: &str| {
            if !taken.iter().any(|held| held == format) {
                taken.push(format.to_owned());
            }
        };
        for taker in self.paste_takers() {
            match taker {
                Taker::Typing => add(formats::TEXT),
                Taker::Listener(listener) => {
                    for format in listener.formats.borrow().iter() {
                        add(format);
                    }
                }
            }
        }
        if taken.is_empty() && self.focus_hears_text() {
            taken.push(formats::TEXT.to_owned());
        }
        taken
    }

    /// Gives `pasted` to the nearest taker of its format (`paste_takers`), else, as typing, to
    /// a focus that takes text.
    ///
    /// One the document asked for goes nowhere if the focus moved meanwhile, by a press or a dialog
    /// opening say: it was for what had it.
    pub(crate) fn paste_focused(&mut self, pasted: ClipItem) {
        let asked = self.input.paste_for.take();
        if asked.is_some_and(|asked| asked != self.input.focused) {
            return;
        }
        self.input.paste_asked = asked.is_some();
        let taker = self.paste_takers().into_iter().find(|taker| match taker {
            Taker::Typing => pasted.format == formats::TEXT,
            Taker::Listener(listener) => {
                listener.formats.borrow().contains(&pasted.format) && !listener.on_paste.is_empty()
            }
        });
        match taker {
            Some(Taker::Listener(listener)) => self.lend(|| listener.on_paste.call(pasted)),
            Some(Taker::Typing) | None => {
                if let Some(text) = pasted.as_text() {
                    self.text_focused(&text);
                }
            }
        }
    }

    /// Whether the paste being handled is one asked for (`Requests::request_paste`), not typed.
    pub fn paste_asked(&self) -> bool {
        self.input.paste_asked
    }

    fn focus_hears_text(&self) -> bool {
        self.input
            .focused
            .and_then(|focused| focus_of(self.arena.get(focused)))
            .is_some_and(|focus| !focus.on_text.is_empty())
    }
}
