use std::cell::RefCell;
use std::rc::Rc;

use be_lib_stable_hash::HashMap;

use crate::{
    ChildId, DockChild, DockChildClose, DockChildHosted, DockChildRequest, DockDeclaration,
    DockDeclaredChild, DockHold, DockMessage, DockRequest, DockTabPath, EditorInstanceId,
};

/// The docks of the children an instance placed, which it hosts in its own: what each declares and
/// asks, as the host spliced it (`DockUpdate::Child`, `DockUpdate::ChildRequest`), and what the
/// instance says it does with each (`DockMessage::Host`, `DockMessage::Close`).
#[derive(Default)]
pub struct ChildDocks {
    declared: HashMap<ChildId, Rc<DockDeclaration>>,
    /// The `epoch` of the last declaration or withdrawal heard for each child.
    seen: HashMap<ChildId, u64>,
    requests: Vec<(ChildId, Vec<ChildId>, DockRequest)>,
    /// How many restores each child asked for that this instance has taken, which each hold of
    /// the child carries (`DockHosted::restored`).
    restored: HashMap<ChildId, u64>,
    hosting: HashMap<ChildId, DockHold>,
    sent: HashMap<ChildId, (DockHold, u64)>,
    closing: Vec<(ChildId, DockTabPath)>,
}

impl ChildDocks {
    pub fn hear_child(&mut self, child: DockDeclaredChild) {
        self.seen.insert(child.child, child.epoch);
        match child.declaration {
            Some(declaration) => {
                let declaration =
                    declaration.heard_after(self.declared.get(&child.child).map(|held| &**held));
                self.declared.insert(child.child, Rc::new(declaration))
            }
            None => self.declared.remove(&child.child),
        };
    }

    pub fn hear_request(&mut self, request: DockChildRequest) {
        self.requests
            .push((request.child, request.owner, request.request));
    }

    pub fn declared(&self, child: ChildId) -> Option<Rc<DockDeclaration>> {
        self.declared.get(&child).cloned()
    }

    /// What each child that declares a dock declares.
    pub fn declarations(&self) -> impl Iterator<Item = &DockDeclaration> {
        self.declared.values().map(|declaration| &**declaration)
    }

    /// Hands `take` the requests `child` and its descendants made, in order, with the owner
    /// each came from. `take` answers whether it took one: one it leaves waits for the next
    /// call, and so does every later one from the same owner or a descendant of it, while
    /// other owners' requests go on past it. Each restore taken counts in the child's holds
    /// (`DockHosted::restored`), so the asker knows what the instance hosts from then on has it.
    /// `docks` is not borrowed while `take` runs. Whether what the instance says changed.
    pub fn take_requests(
        docks: &RefCell<Self>,
        child: ChildId,
        take: &mut dyn FnMut(&[ChildId], &DockRequest) -> bool,
    ) -> bool {
        let held: Vec<_> = docks
            .borrow_mut()
            .requests
            .extract_if(.., |request| request.0 == child)
            .collect();
        let mut restored = 0;
        let mut waiting: Vec<Vec<ChildId>> = Vec::new();
        let mut left = Vec::new();
        for request in held {
            let (_, owner, asked) = &request;
            let behind = waiting.iter().any(|waiting| owner.starts_with(waiting));
            if !behind && take(owner, asked) {
                if matches!(asked, DockRequest::Restore(_)) {
                    restored += 1;
                }
                continue;
            }
            if !behind {
                waiting.push(owner.clone());
            }
            left.push(request);
        }
        let mut docks = docks.borrow_mut();
        docks.requests.splice(0..0, left);
        if restored > 0 {
            *docks.restored.entry(child).or_default() += restored;
        }
        restored > 0
    }

    /// Says what the instance does with `child`'s dock now: whether that changed.
    pub fn host(&mut self, child: ChildId, hold: DockHold) -> bool {
        if self.hosting.get(&child) == Some(&hold) {
            return false;
        }
        if matches!(hold, DockHold::Released) {
            // A child let go takes none of what it still asks for.
            let dropped = self
                .requests
                .extract_if(.., |request| request.0 == child)
                .filter(|(_, _, request)| matches!(request, DockRequest::Restore(_)))
                .count();
            *self.restored.entry(child).or_default() += dropped as u64;
        }
        self.hosting.insert(child, hold);
        true
    }

    pub fn close(&mut self, child: ChildId, tab: DockTabPath) {
        self.closing.push((child, tab));
    }

    /// The children whose tabs the instance holds.
    pub fn hosting(&self) -> Vec<ChildId> {
        self.hosting
            .iter()
            .filter(|(_, hold)| !matches!(hold, DockHold::Released))
            .map(|(child, _)| *child)
            .collect()
    }

    /// What the instance, `instance`, has to say of its children's docks since the last call.
    pub fn take_messages(&mut self, instance: EditorInstanceId) -> Vec<DockMessage> {
        let mut messages = Vec::new();
        // Each hold goes with the epoch heard last, and goes again when either changes: a
        // declaration heard is answered, placing it unless the instance said otherwise.
        let mut children: Vec<ChildId> = self
            .hosting
            .keys()
            .chain(self.seen.keys())
            .copied()
            .collect();
        children.sort();
        children.dedup();
        for child in children {
            let mut hold = self
                .hosting
                .get(&child)
                .cloned()
                .unwrap_or(DockHold::Placing);
            if let DockHold::Hosted(hosted) = &mut hold {
                hosted.restored = self.restored.get(&child).copied().unwrap_or(0);
            }
            let seen = self.seen.get(&child).copied().unwrap_or(0);
            let sent = self.sent.get(&child);
            if sent.is_some_and(|(held, at)| *held == hold && *at == seen)
                || (sent.is_none() && matches!(hold, DockHold::Released))
            {
                continue;
            }
            self.sent.insert(child, (hold.clone(), seen));
            messages.push(DockMessage::Host(DockChildHosted {
                child: DockChild { instance, child },
                hold,
                seen,
            }));
        }
        for (child, tab) in self.closing.drain(..) {
            messages.push(DockMessage::Close(DockChildClose {
                child: DockChild { instance, child },
                tab,
            }));
        }
        messages
    }
}

#[cfg(test)]
mod tests;
