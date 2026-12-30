use crate::input::{Key, KeyPhase, KeyPress};
use crate::node::{NodeId, NodeRef};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyInput {
    Press(KeyPress),
    Tap(Key),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct KeyTarget {
    pub node: Option<NodeId>,
    pub typing: bool,
    /// It is a text with a caret, typed into or only read.
    pub caret: bool,
    pub program: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeyEvent {
    pub input: KeyInput,
    pub phase: KeyPhase,
    pub target: KeyTarget,
}

impl KeyEvent {
    pub fn key(&self) -> Key {
        match self.input {
            KeyInput::Press(press) => press.key,
            KeyInput::Tap(key) => key,
        }
    }

    pub fn press(&self) -> Option<KeyPress> {
        match self.input {
            KeyInput::Press(press) => Some(press),
            KeyInput::Tap(_) => None,
        }
    }

    pub fn tap(&self) -> Option<Key> {
        match self.input {
            KeyInput::Tap(key) => Some(key),
            KeyInput::Press(_) => None,
        }
    }

    pub fn held(&self) -> bool {
        self.phase == KeyPhase::Held
    }
}

/// What a key listener that answers `true` does to the view afterwards: `Focus` scrolls
/// the focus into view, as typing into a field far down a scroll does; `Nothing` leaves
/// the view where it is, for a listener that reveals something else itself (a `SearchList`
/// row it highlights while the field keeps the focus).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyReveal {
    Focus,
    Nothing,
}

#[derive(Clone)]
pub enum KeyAt {
    Host,
    Window,
    Root,
    Node(NodeRef),
    Control(NodeRef),
}

impl KeyAt {
    pub fn node(&self, root: Option<NodeId>) -> Option<NodeId> {
        match self {
            KeyAt::Root => root,
            KeyAt::Node(node) | KeyAt::Control(node) => node.try_get(),
            KeyAt::Host | KeyAt::Window => None,
        }
    }
}

pub type KeyHandler = dyn Fn(KeyEvent) -> bool;
