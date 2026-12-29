use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use be_lib_stable_hash::HashMap;

use crate::{
    ChildId, DockChild, DockChildEdit, DockChildEvent, DockChildHosted, DockChildRequest,
    DockDeclaration, DockDeclaredChild, DockHold, DockJoined, DockJoinedEdit, DockLeft,
    DockMessage, DockNodeId, DockRefusal, DockRequest, DockTabEvent, DockTreeNode, DockUpdate,
    EditorInstanceId, HeldTree,
};

/// The layout tree of a dock joined in an instance's: a child's own, or that of one placed within
/// it.
#[derive(Clone, Debug)]
pub struct ChildTree {
    /// Whose it is, and in place of which tab.
    pub joined: DockJoined,
    pub tree: HeldTree,
}

/// The docks of the children an instance placed, which it hosts in its own: what each declares and
/// asks, as the host spliced it (`DockUpdate::Child`, `DockUpdate::ChildRequest`), the layout tree
/// of each and of those within it, and what the instance says it does with each
/// (`DockMessage::Host`, `DockMessage::Event`).
#[derive(Default)]
pub struct ChildDocks {
    declared: HashMap<ChildId, Rc<DockDeclaration>>,
    trees: BTreeMap<u64, ChildTree>,
    /// The children that changed a tree since `take_edited`.
    edited: Vec<ChildId>,
    requests: Vec<(ChildId, DockRequest)>,
    hosting: HashMap<ChildId, DockHold>,
    sent: HashMap<ChildId, (DockHold, u64)>,
    /// The children whose hold or whose own tree changed since `take_messages`, in order.
    unsent: BTreeSet<ChildId>,
    edits: Vec<(ChildId, u64, crate::DockEdit)>,
    events: Vec<(ChildId, DockTabEvent)>,
    /// The instance did something with one since `take_messages`.
    owed: bool,
}

impl ChildDocks {
    /// Hears `update` if it is of a child.
    pub fn hear(&mut self, update: DockUpdate) {
        match update {
            DockUpdate::Child(child) => self.hear_child(child),
            DockUpdate::Joined(joined) => {
                self.edited(joined.child);
                self.unsent.insert(joined.child);
                let tree = HeldTree::default();
                self.trees.insert(joined.tree, ChildTree { joined, tree });
            }
            DockUpdate::ChildEdit(DockJoinedEdit { child, tree, edit }) => {
                let Some(held) = self.trees.get_mut(&tree) else {
                    return;
                };
                // One the instance's own changes overtook is dropped by whoever sent it too.
                let taken = held.tree.take(&edit);
                let heard = held.tree.acknowledge();
                self.edits.extend(heard.map(|edit| (child, tree, edit)));
                if taken.is_ok() {
                    self.edited(child);
                }
            }
            DockUpdate::Left(DockLeft { child, tree }) => {
                self.trees.remove(&tree);
                self.edited(child);
                self.unsent.insert(child);
            }
            DockUpdate::ChildRequest(DockChildRequest { child, request }) => {
                self.requests.push((child, request));
            }
            DockUpdate::Hosted(_) | DockUpdate::Edit(_) | DockUpdate::Event(_) => {}
        }
    }

    fn hear_child(&mut self, child: DockDeclaredChild) {
        match child.declaration {
            Some(declaration) => {
                let declaration =
                    declaration.heard_after(self.declared.get(&child.child).map(|held| &**held));
                self.declared.insert(child.child, Rc::new(declaration))
            }
            None => self.declared.remove(&child.child),
        };
    }

    fn edited(&mut self, child: ChildId) {
        if !self.edited.contains(&child) {
            self.edited.push(child);
        }
    }

    pub fn declared(&self, child: ChildId) -> Option<Rc<DockDeclaration>> {
        self.declared.get(&child).cloned()
    }

    /// What each child that declares a dock declares.
    pub fn declarations(&self) -> impl Iterator<Item = &DockDeclaration> {
        self.declared.values().map(|declaration| &**declaration)
    }

    /// The layout trees of `child`'s dock, its own first and each after the one it is joined in.
    pub fn trees(&self, child: ChildId) -> Vec<ChildTree> {
        let mut trees: Vec<ChildTree> = (self.trees.values())
            .filter(|held| held.joined.child == child)
            .cloned()
            .collect();
        trees.sort_by_key(|held| (held.joined.owner.len(), held.joined.tree));
        trees
    }

    /// Whether `child`, or one within it, changed a layout tree since the last call.
    pub fn take_edited(&mut self, child: ChildId) -> bool {
        self.edited.extract_if(.., |held| *held == child).count() > 0
    }

    /// Changes the layout tree `tree` as the user did.
    pub fn change(
        &mut self,
        tree: u64,
        put: Vec<DockTreeNode>,
        gone: Vec<DockNodeId>,
    ) -> Result<(), DockRefusal> {
        let Some(held) = self.trees.get_mut(&tree) else {
            return Ok(());
        };
        let edit = held.tree.change(put, gone)?;
        let child = held.joined.child;
        self.edits.extend(edit.map(|edit| (child, tree, edit)));
        self.owed |= !self.edits.is_empty();
        Ok(())
    }

    /// What `child` and those within it asked since the last call, in order.
    pub fn take_requests(&mut self, child: ChildId) -> Vec<DockRequest> {
        let asked = self.requests.extract_if(.., |request| request.0 == child);
        asked.map(|(_, request)| request).collect()
    }

    /// Says what the instance does with `child`'s dock now.
    pub fn host(&mut self, child: ChildId, hold: DockHold) {
        if self.hosting.get(&child) == Some(&hold) {
            return;
        }
        if matches!(hold, DockHold::Released) {
            // A child let go takes none of what it still asks for.
            self.requests.retain(|request| request.0 != child);
        }
        self.hosting.insert(child, hold);
        self.unsent.insert(child);
        self.owed = true;
    }

    /// What the user does with a tab of `child`'s.
    pub fn tell(&mut self, child: ChildId, event: DockTabEvent) {
        self.events.push((child, event));
        self.owed = true;
    }

    /// The children whose tabs the instance holds.
    pub fn hosting(&self) -> Vec<ChildId> {
        self.hosting
            .iter()
            .filter(|(_, hold)| !matches!(hold, DockHold::Released))
            .map(|(child, _)| *child)
            .collect()
    }

    /// The number of `child`'s own layout tree, 0 while it has none.
    fn own_tree(&self, child: ChildId) -> u64 {
        let mut trees = self.trees.values().map(|held| &held.joined);
        let own = trees.find(|joined| joined.child == child && joined.owner.is_empty());
        own.map_or(0, |joined| joined.tree)
    }

    /// Whether the instance has something to say of what it did.
    pub fn owes(&self) -> bool {
        self.owed
    }

    /// What the instance, `instance`, has to say of its children's docks since the last call.
    pub fn take_messages(&mut self, instance: EditorInstanceId) -> Vec<DockMessage> {
        self.owed = false;
        let mut messages = Vec::new();
        // Each hold goes with the child's tree, and goes again when either changes: a dock heard
        // of is answered, placing it unless the instance said otherwise.
        for child in std::mem::take(&mut self.unsent) {
            let hold = self.hosting.get(&child).cloned();
            let joined = || self.trees.values().any(|held| held.joined.child == child);
            let Some(hold) = hold.or_else(|| joined().then_some(DockHold::Placing)) else {
                continue;
            };
            let tree = self.own_tree(child);
            let sent = self.sent.get(&child);
            if sent.is_some_and(|(held, at)| *held == hold && *at == tree)
                || (sent.is_none() && matches!(hold, DockHold::Released))
            {
                continue;
            }
            self.sent.insert(child, (hold.clone(), tree));
            messages.push(DockMessage::Host(DockChildHosted {
                child: DockChild { instance, child },
                hold,
                tree,
            }));
        }
        for (child, tree, edit) in self.edits.drain(..) {
            messages.push(DockMessage::ChildEdit(DockChildEdit {
                child: DockChild { instance, child },
                tree,
                edit,
            }));
        }
        for (child, event) in self.events.drain(..) {
            messages.push(DockMessage::Event(DockChildEvent {
                child: DockChild { instance, child },
                event,
            }));
        }
        messages
    }
}
