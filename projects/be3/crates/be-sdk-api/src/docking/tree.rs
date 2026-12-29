//! One owner's layout tree at its two ends (projects/be3/guides/apps/children.md): `OwnedTree` at
//! the app that declares it and `HeldTree` at who shows it and carries out what the user does with
//! it. Each changes it at once and sends the other an edit; the two come to the same tree.
//!
//! Each end numbers its edits, and each edit says how many of the other's it was made with. The
//! holder's always stand. An owner's is dropped where it touches what the holder changed without
//! its having heard, so the owner, which hears the same edits in the same order, knows without
//! being told. A holder that changes nothing sends an empty edit now and then, by which the owner
//! knows what it has dealt with.

use std::collections::{BTreeMap, VecDeque};

use be_lib_stable_hash::{HashMap, HashSet};

use crate::{
    DecodeError, DockEdit, DockLength, DockNodeId, DockNodeKind, DockNodePlace, DockParent,
    DockTabHold, DockTreeNode, DockWindowOpening, MAX_DOCK_NESTING, collection, string,
};

/// Why an edit was not carried out. No part of it was.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DockRefusal {
    /// The holder has changed what it touches since. The owner makes it again if it still wants it.
    Overtaken,
    /// It puts this node in one that is not there.
    NoParent(DockNodeId),
    /// It puts this node, by way of its parents, in itself.
    Circle(DockNodeId),
    /// It puts this node where its parent has no place for one.
    Misplaced(DockNodeId),
    /// It names this node twice.
    Twice(DockNodeId),
    /// It was made with edits the holder never sent.
    Ahead,
}

#[derive(Clone, Debug, PartialEq)]
struct Held {
    node: DockTreeNode,
    /// The holder's edit that last changed it, and the last that moved it to another parent.
    touched: u64,
    moved: u64,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Tree {
    nodes: BTreeMap<DockNodeId, Held>,
    /// The holder's edit that took away each node the owner may not have heard is gone.
    gone: HashMap<DockNodeId, u64>,
    /// How many of its own edits the holder made, and of the owner's it has dealt with.
    held: u64,
    owned: u64,
    /// The owner's edits made with fewer of the holder's than this are dropped.
    dropped: u64,
}

/// The owner's edits a holder deals with before it says so, where it sends none of its own.
const ACKNOWLEDGED: u64 = 16;

fn own_parent(node: &DockTreeNode) -> Option<&DockNodeId> {
    let parent = node.parent.as_ref()?;
    (parent.up == 0).then_some(&parent.id)
}

/// Whether `place` is one that `parent`, a node of the kind, has for `child`.
fn fits(child: &DockNodeKind, place: &DockNodePlace, parent: Option<&DockNodeKind>) -> bool {
    use DockNodeKind::{Split, Stack, Tab, View, Window};
    match (place, parent) {
        (DockNodePlace::Body, Some(Tab(_))) => matches!(child, View(_) | Stack(_) | Split(_)),
        (DockNodePlace::Body, None | Some(Window)) | (DockNodePlace::Side(_), Some(Split(_))) => {
            matches!(child, Stack(_) | Split(_))
        }
        (DockNodePlace::Free(_), None) => matches!(child, Window),
        (DockNodePlace::At(_), Some(Stack(_))) => matches!(child, Tab(_)),
        _ => false,
    }
}

/// The one place `node` takes in its parent, where that holds one node in each.
fn alone(node: &DockTreeNode) -> Option<(Option<DockParent>, bool)> {
    match &node.place {
        DockNodePlace::Body => Some((node.parent.clone(), false)),
        DockNodePlace::Side(side) => Some((node.parent.clone(), side.second)),
        DockNodePlace::At(_) | DockNodePlace::Free(_) => None,
    }
}

impl Tree {
    fn nodes(&self) -> impl Iterator<Item = &DockTreeNode> {
        self.nodes.values().map(|held| &held.node)
    }

    /// The view of the first tab in what fills the dock.
    fn first_view(&self) -> Option<u64> {
        let rank = |place: &DockNodePlace| match place {
            DockNodePlace::At(at) => *at,
            DockNodePlace::Side(side) => u32::from(side.second),
            DockNodePlace::Body | DockNodePlace::Free(_) => 0,
        };
        let mut within: HashMap<&DockNodeId, Vec<&DockTreeNode>> = HashMap::default();
        let mut next: Vec<&DockTreeNode> = Vec::new();
        for node in self.nodes() {
            match own_parent(node) {
                Some(parent) => within.entry(parent).or_default().push(node),
                None if node.parent.is_none() && node.place == DockNodePlace::Body => {
                    next.push(node);
                }
                None => {}
            }
        }
        while let Some(node) = next.pop() {
            if let DockNodeKind::View(view) = node.kind {
                return Some(view);
            }
            let mut held = within.remove(&node.id).unwrap_or_default();
            held.sort_by_key(|child| std::cmp::Reverse(rank(&child.place)));
            next.extend(held);
        }
        None
    }

    /// The holder's edit after which `edit`, an owner's, no longer stands, if there is one.
    fn overtaken(&self, edit: &DockEdit) -> Option<u64> {
        let put: HashMap<&DockNodeId, &DockTreeNode> =
            edit.put.iter().map(|node| (&node.id, node)).collect();
        let gone: HashSet<&DockNodeId> = edit.gone.iter().collect();
        let changed = |id: &DockNodeId| {
            let held = self.nodes.get(id).map(|held| held.touched);
            held.or_else(|| self.gone.get(id).copied())
        };
        let ids = edit.put.iter().map(|node| &node.id).chain(&edit.gone);
        let mut latest = ids.filter_map(changed).max().unwrap_or(0);
        for node in &edit.put {
            let mut next = own_parent(node);
            // As many steps as there are nodes: one more is a circle, which `check` finds.
            for _ in 0..=self.nodes.len() + put.len() {
                let Some(id) = next else {
                    break;
                };
                if let Some(put) = put.get(id) {
                    next = own_parent(put);
                } else if let Some(held) = self.nodes.get(id) {
                    latest = latest.max(held.moved);
                    next = own_parent(&held.node);
                } else {
                    latest = latest.max(self.gone.get(id).copied().unwrap_or(0));
                    next = None;
                }
            }
        }
        if !gone.is_empty() {
            for held in self.nodes.values() {
                let id = &held.node.id;
                if own_parent(&held.node).is_some_and(|parent| gone.contains(parent))
                    && !gone.contains(id)
                    && !put.contains_key(id)
                {
                    latest = latest.max(held.moved);
                }
            }
        }
        (latest > edit.against).then_some(latest)
    }

    /// Whether the tree would still be one with `edit` carried out.
    fn check(&self, edit: &DockEdit) -> Result<(), DockRefusal> {
        let mut put: HashMap<&DockNodeId, &DockTreeNode> = HashMap::default();
        let gone: HashSet<&DockNodeId> = edit.gone.iter().collect();
        for node in &edit.put {
            if put.insert(&node.id, node).is_some() || gone.contains(&node.id) {
                return Err(DockRefusal::Twice(node.id.clone()));
            }
        }
        let then = |id: &DockNodeId| match put.get(id) {
            Some(node) => Some(*node),
            None => (self.nodes.get(id).filter(|_| !gone.contains(id))).map(|held| &held.node),
        };
        let mut taken: HashSet<(Option<DockParent>, bool)> = HashSet::default();
        for node in self.nodes() {
            if gone.contains(&node.id) || put.contains_key(&node.id) {
                continue;
            }
            if let Some(parent) = own_parent(node)
                && gone.contains(parent)
            {
                return Err(DockRefusal::NoParent(node.id.clone()));
            }
            taken.extend(alone(node));
        }
        for node in &edit.put {
            let of = |id| then(id).ok_or_else(|| DockRefusal::NoParent(node.id.clone()));
            let outside = node.parent.as_ref().is_some_and(|parent| parent.up > 0);
            let fits = match own_parent(node) {
                Some(id) => fits(&node.kind, &node.place, Some(&of(id)?.kind)),
                // Only a tab goes out of its owner's dock, into a stack of another's.
                None if outside => matches!(
                    (&node.kind, &node.place),
                    (DockNodeKind::Tab(_), DockNodePlace::At(_))
                ),
                None => fits(&node.kind, &node.place, None),
            };
            if !fits || alone(node).is_some_and(|place| !taken.insert(place)) {
                return Err(DockRefusal::Misplaced(node.id.clone()));
            }
            let mut next = own_parent(node);
            for _ in 0..self.nodes.len() + put.len() {
                match next {
                    Some(id) if *id == node.id => break,
                    Some(id) => next = own_parent(of(id)?),
                    None => break,
                }
            }
            if next.is_some() {
                return Err(DockRefusal::Circle(node.id.clone()));
            }
        }
        // A tab or split whose children stay as they are may have changed what it is.
        for node in self.nodes().filter(|node| !put.contains_key(&node.id)) {
            if let Some(parent) = own_parent(node).and_then(|id| put.get(id))
                && !gone.contains(&node.id)
                && !fits(&node.kind, &node.place, Some(&parent.kind))
            {
                return Err(DockRefusal::Misplaced(node.id.clone()));
            }
        }
        Ok(())
    }

    /// Carries out `edit`, one the holder made if `by_holder`.
    fn carry_out(&mut self, edit: &DockEdit, by_holder: bool) {
        for id in &edit.gone {
            self.nodes.remove(id);
            if by_holder {
                self.gone.insert(id.clone(), self.held);
            }
        }
        for node in &edit.put {
            self.gone.remove(&node.id);
            let before = self.nodes.get(&node.id);
            let (mut touched, mut moved) = before.map_or((0, 0), |held| (held.touched, held.moved));
            if by_holder {
                touched = self.held;
                if before.is_none_or(|held| held.node.parent != node.parent) {
                    moved = self.held;
                }
            }
            let held = Held {
                node: node.clone(),
                touched,
                moved,
            };
            self.nodes.insert(node.id.clone(), held);
        }
    }

    /// Takes the owner's next edit.
    fn take(&mut self, edit: &DockEdit) -> Result<(), DockRefusal> {
        self.owned += 1;
        if edit.against > self.held {
            return Err(DockRefusal::Ahead);
        }
        if edit.against < self.dropped {
            return Err(DockRefusal::Overtaken);
        }
        self.gone.retain(|_, at| *at > edit.against);
        if let Some(after) = self.overtaken(edit) {
            self.dropped = after;
            return Err(DockRefusal::Overtaken);
        }
        self.check(edit)?;
        self.carry_out(edit, false);
        Ok(())
    }

    /// Carries out the holder's next edit.
    fn change(&mut self, edit: &DockEdit) -> Result<(), DockRefusal> {
        self.check(edit)?;
        self.held += 1;
        self.carry_out(edit, true);
        Ok(())
    }

    /// What of `put` and `gone` changes anything here.
    fn needed(&self, put: Vec<DockTreeNode>, gone: Vec<DockNodeId>) -> DockEdit {
        let changed = |node: &DockTreeNode| {
            let held = self.nodes.get(&node.id);
            held.is_none_or(|held| held.node != *node)
        };
        DockEdit {
            against: 0,
            put: put.into_iter().filter(changed).collect(),
            gone: (gone.into_iter())
                .filter(|id| self.nodes.contains_key(id))
                .collect(),
        }
    }
}

impl DockEdit {
    pub fn validate(&self) -> Result<(), DecodeError> {
        collection(self.put.len())?;
        collection(self.gone.len())?;
        self.gone.iter().try_for_each(DockNodeId::validate)?;
        self.put.iter().try_for_each(DockTreeNode::validate)
    }

    pub fn is_empty(&self) -> bool {
        self.put.is_empty() && self.gone.is_empty()
    }
}

impl DockNodeId {
    pub(super) fn validate(&self) -> Result<(), DecodeError> {
        match self {
            Self::Own(name) => string(name),
            Self::Made(_) => Ok(()),
        }
    }
}

impl DockTreeNode {
    pub fn validate(&self) -> Result<(), DecodeError> {
        self.id.validate()?;
        if let Some(parent) = &self.parent {
            parent.id.validate()?;
            if parent.up as usize > MAX_DOCK_NESTING {
                return Err(DecodeError::LimitExceeded("dock nesting"));
            }
        }
        let length = |points: f32| points.is_finite() && points >= 0.0;
        let fine = match &self.place {
            DockNodePlace::Body | DockNodePlace::At(_) => true,
            DockNodePlace::Side(side) => match side.length {
                DockLength::Share(given) | DockLength::Points(given) => length(given),
            },
            DockNodePlace::Free(free) => {
                free.placed.as_deref().map_or(Ok(()), string)?;
                match free.opens {
                    DockWindowOpening::At(rect) => {
                        let sides = [rect.min.x, rect.min.y, rect.max.x, rect.max.y];
                        sides.iter().all(|side| side.is_finite())
                    }
                    DockWindowOpening::Sized(size) | DockWindowOpening::Filling(size) => {
                        length(size.x) && length(size.y)
                    }
                }
            }
        };
        let fine = fine
            && match &self.kind {
                DockNodeKind::Stack(stack) => {
                    stack.active.as_ref().map_or(Ok(()), DockNodeId::validate)?;
                    stack
                        .area
                        .as_ref()
                        .map_or(Ok(()), |area| string(&area.key))?;
                    length(stack.sidebar)
                }
                DockNodeKind::Tab(DockTabHold::Together(share)) => (0.0..=1.0).contains(share),
                _ => true,
            };
        fine.then_some(()).ok_or(DecodeError::MalformedPayload)
    }
}

/// A tree at who shows it, whose word on it is the last.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HeldTree {
    now: Tree,
    /// How many of the owner's edits the owner was told are dealt with.
    acknowledged: u64,
}

impl HeldTree {
    pub fn nodes(&self) -> impl Iterator<Item = &DockTreeNode> {
        self.now.nodes()
    }

    pub fn node(&self, id: &DockNodeId) -> Option<&DockTreeNode> {
        Some(&self.now.nodes.get(id)?.node)
    }

    /// The view of the first tab in what fills the dock.
    pub fn first_view(&self) -> Option<u64> {
        self.now.first_view()
    }

    /// Whether `view` is what a stack shows while it holds no tab.
    pub fn is_of_empty(&self, view: u64) -> bool {
        self.nodes().any(
            |node| matches!(&node.kind, DockNodeKind::Stack(stack) if stack.empty == Some(view)),
        )
    }

    /// Takes the next edit the owner sent, whole or not at all.
    pub fn take(&mut self, edit: &DockEdit) -> Result<(), DockRefusal> {
        self.now.take(edit)
    }

    /// The edit that tells the owner what was dealt with, once it is due.
    pub fn acknowledge(&mut self) -> Option<DockEdit> {
        (self.now.owned - self.acknowledged >= ACKNOWLEDGED).then(|| self.send(DockEdit::default()))
    }

    fn send(&mut self, mut edit: DockEdit) -> DockEdit {
        edit.against = self.now.owned;
        self.acknowledged = self.now.owned;
        self.now.held += 1;
        self.now.carry_out(&edit, true);
        edit
    }

    /// Puts and takes away nodes, and answers the edit to send the owner, if anything changed.
    pub fn change(
        &mut self,
        put: Vec<DockTreeNode>,
        gone: Vec<DockNodeId>,
    ) -> Result<Option<DockEdit>, DockRefusal> {
        let edit = self.now.needed(put, gone);
        if edit.is_empty() {
            return Ok(None);
        }
        self.now.check(&edit)?;
        Ok(Some(self.send(edit)))
    }
}

/// A tree at its owner, as its holder has it once it has taken what the owner sent.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct OwnedTree {
    now: Tree,
    /// What the owner sent that the holder is not known to have dealt with, and the tree before
    /// it, where there is any.
    sent: VecDeque<DockEdit>,
    before: Option<Tree>,
}

impl OwnedTree {
    pub fn nodes(&self) -> impl Iterator<Item = &DockTreeNode> {
        self.now.nodes()
    }

    pub fn node(&self, id: &DockNodeId) -> Option<&DockTreeNode> {
        Some(&self.now.nodes.get(id)?.node)
    }

    /// Puts and takes away nodes, and answers the edit to send the holder, if anything changed.
    pub fn change(
        &mut self,
        put: Vec<DockTreeNode>,
        gone: Vec<DockNodeId>,
    ) -> Result<Option<DockEdit>, DockRefusal> {
        let mut edit = self.now.needed(put, gone);
        if edit.is_empty() {
            return Ok(None);
        }
        edit.against = self.now.held;
        self.now.check(&edit)?;
        if self.before.is_none() {
            self.before = Some(self.now.clone());
        }
        self.now.owned += 1;
        self.now.carry_out(&edit, false);
        self.sent.push_back(edit.clone());
        Ok(Some(edit))
    }

    /// Hears the holder's next edit. What the owner sent that it overtook is undone, so an owner
    /// that puts what it wants in the tree again after each of these loses nothing. Answers what
    /// changed.
    pub fn hear(&mut self, edit: &DockEdit) -> Result<DockEdit, DockRefusal> {
        let mut touched: Vec<DockNodeId> = Vec::new();
        let mut before = self.before.as_ref().unwrap_or(&self.now).clone();
        let mut heard = 0;
        while before.owned < edit.against {
            let sent = self.sent.get(heard).ok_or(DockRefusal::Ahead)?;
            // What stands in the holder's tree does so here.
            let _ = before.take(sent);
            touch(&mut touched, sent);
            heard += 1;
        }
        before.change(edit)?;
        self.sent.drain(..heard);
        touch(&mut touched, edit);
        let mut now = before.clone();
        for sent in &self.sent {
            let _ = now.take(sent);
            touch(&mut touched, sent);
        }
        touched.sort();
        touched.dedup();
        let was = std::mem::replace(&mut self.now, now);
        self.before = (!self.sent.is_empty()).then_some(before);
        let mut changed = DockEdit::default();
        for id in touched {
            match (was.nodes.get(&id), self.now.nodes.get(&id)) {
                (was, Some(now)) if was.is_none_or(|was| was.node != now.node) => {
                    changed.put.push(now.node.clone());
                }
                (Some(_), None) => changed.gone.push(id),
                _ => {}
            }
        }
        Ok(changed)
    }
}

fn touch(touched: &mut Vec<DockNodeId>, edit: &DockEdit) {
    touched.extend(edit.put.iter().map(|node| node.id.clone()));
    touched.extend(edit.gone.iter().cloned());
}

#[cfg(test)]
mod tests;
