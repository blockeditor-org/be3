use std::collections::VecDeque;

use super::*;
use crate::{
    DockDirection, DockFree, DockLength, DockSide, DockStack, DockTabHold, DockWindowOpening,
};

mod a_circle_two_ends_make_together_is_overtaken_not_refused;
mod an_edit_that_would_break_the_tree_is_refused_whole;
mod an_owner_changing_its_tree_by_itself_keeps_only_what_the_holder_may_not_have;
mod an_owner_drops_what_the_holder_dropped_without_being_told;
mod an_owner_loses_no_update_while_the_user_never_stops;
mod two_ends_changing_a_tree_at_random_come_to_the_same_one;

fn own(name: &str) -> DockNodeId {
    DockNodeId::Own(name.to_owned())
}

fn node(
    id: DockNodeId,
    parent: Option<&DockNodeId>,
    place: DockNodePlace,
    kind: DockNodeKind,
) -> DockTreeNode {
    let parent = parent.map(|id| DockParent {
        up: 0,
        id: id.clone(),
    });
    DockTreeNode {
        id,
        parent,
        place,
        kind,
    }
}

fn stack() -> DockNodeKind {
    DockNodeKind::Stack(DockStack {
        active: None,
        vertical: false,
        icons_only: false,
        sidebar: 180.0,
        keep: false,
        area: None,
        empty: None,
        bare: false,
        hide_empty_bar: false,
        first_page_of: None,
    })
}

fn side(second: bool, length: DockLength) -> DockNodePlace {
    DockNodePlace::Side(DockSide { second, length })
}

fn window(at: f32) -> DockNodePlace {
    let min = crate::Pos2::new(at, at);
    let rect = crate::Rect::from_min_size(min, crate::Vec2::new(300.0, 200.0));
    DockNodePlace::Free(DockFree {
        opens: DockWindowOpening::At(rect),
        placed: None,
        hidden: false,
        order: 0,
    })
}

/// A window the user made at `at`, with a stack of its own, which is `id`.
fn floating(id: &DockNodeId, at: f32) -> [DockTreeNode; 2] {
    let DockNodeId::Made(number) = *id else {
        panic!("the user makes no node an owner named");
    };
    let frame = DockNodeId::Made(number + 1_000);
    let inside = node(id.clone(), Some(&frame), DockNodePlace::Body, stack());
    [node(frame, None, window(at), DockNodeKind::Window), inside]
}

/// A guest drawn with no framework: panels it opens and closes in its stack `main`, beside its
/// stack `side`, wherever the user has moved them since.
#[derive(Default)]
struct Guest {
    tree: OwnedTree,
    open: Vec<String>,
}

impl Guest {
    /// Works what it wants into the tree as it is: its two stacks, and the panels it has open.
    fn declare(&mut self) -> Option<DockEdit> {
        let mut put = Vec::new();
        let there = |id: &DockNodeId| self.tree.node(id).is_some();
        if !there(&own("main")) {
            let split = own("split");
            let half = |second| side(second, DockLength::Share(0.5));
            put.extend([
                node(
                    split.clone(),
                    None,
                    DockNodePlace::Body,
                    DockNodeKind::Split(DockDirection::Horizontal),
                ),
                node(own("side"), Some(&split), half(false), stack()),
                node(own("main"), Some(&split), half(true), stack()),
            ]);
        }
        for (view, name) in self.open.iter().enumerate() {
            let tab = own(name);
            if !there(&tab) {
                let last = DockNodePlace::At(u32::MAX);
                let body = own(&format!("{name} body"));
                let kind = DockNodeKind::View(view as u64);
                put.push(node(
                    tab.clone(),
                    Some(&own("main")),
                    last,
                    DockNodeKind::Tab(DockTabHold::Locked),
                ));
                put.push(node(body, Some(&tab), DockNodePlace::Body, kind));
            }
        }
        let closed = |held: &&DockTreeNode| match (&held.kind, &held.parent) {
            (DockNodeKind::Tab(_), _) => !self.names(&held.id),
            (DockNodeKind::View(_), Some(tab)) => !self.names(&tab.id),
            _ => false,
        };
        let gone = self.tree.nodes().filter(closed);
        let gone = gone.map(|held| held.id.clone()).collect();
        let edit = self.tree.change(put, gone);
        edit.expect("what a guest wants is a tree")
    }

    fn names(&self, id: &DockNodeId) -> bool {
        matches!(id, DockNodeId::Own(name) if self.open.contains(name))
    }

    fn hear(&mut self, edit: &DockEdit) -> Option<DockEdit> {
        self.tree.hear(edit).expect("the holder's edit stands");
        self.declare()
    }
}

/// A guest and who shows its dock, with what each has sent and the other has yet to hear.
#[derive(Default)]
struct Ends {
    guest: Guest,
    holder: HeldTree,
    up: VecDeque<DockEdit>,
    down: VecDeque<DockEdit>,
}

impl Ends {
    fn new() -> Self {
        let mut ends = Self::default();
        ends.declare();
        ends.settle();
        ends
    }

    fn declare(&mut self) {
        let edit = self.guest.declare();
        self.up.extend(edit);
    }

    fn drag(&mut self, put: Vec<DockTreeNode>, gone: Vec<DockNodeId>) {
        let edit = self.holder.change(put, gone);
        self.down.extend(edit.expect("the user's change stands"));
    }

    /// The holder hears one edit: what came of it.
    fn hear_up(&mut self) -> Option<Result<(), DockRefusal>> {
        let taken = self.holder.take(&self.up.pop_front()?);
        self.down.extend(self.holder.acknowledge());
        Some(taken)
    }

    fn hear_down(&mut self) -> bool {
        let Some(edit) = self.down.pop_front() else {
            return false;
        };
        let answer = self.guest.hear(&edit);
        self.up.extend(answer);
        true
    }

    fn settle(&mut self) {
        while self.hear_up().is_some() || self.hear_down() {}
        let held: Vec<_> = self.holder.nodes().cloned().collect();
        let owned: Vec<_> = self.guest.tree.nodes().cloned().collect();
        assert_eq!(held, owned, "the two ends have the same tree");
    }

    fn tabs(&self) -> Vec<String> {
        let mut tabs: Vec<String> = (self.holder.nodes())
            .filter(|held| matches!(held.kind, DockNodeKind::Tab(_)))
            .filter_map(|held| match &held.id {
                DockNodeId::Own(name) => Some(name.clone()),
                DockNodeId::Made(_) => None,
            })
            .collect();
        tabs.sort();
        tabs
    }

    /// Drags the splitter: only the lengths of the two sides change.
    fn resize(&mut self, share: f32) {
        let split = own("split");
        let sides: Vec<DockTreeNode> = (self.holder.nodes())
            .filter(|held| own_parent(held) == Some(&split))
            .map(|held| {
                let second = matches!(
                    &held.place,
                    DockNodePlace::Side(DockSide { second: true, .. })
                );
                let share = if second { 1.0 - share } else { share };
                DockTreeNode {
                    place: side(second, DockLength::Share(share)),
                    ..held.clone()
                }
            })
            .collect();
        self.drag(sides, Vec::new());
    }
}
