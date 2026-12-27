//! The rows of lists that build those in view alone (`VirtualListNode`), as the document sees them:
//! which hold something of their own and so stay what they are, what ends as one is handed another
//! item, and those made before they are needed.

use super::*;
use crate::interact::pointer;

/// How many rows a list has ready beyond those it shows until its first row leaves, from when on
/// each that leaves is the next one that comes.
pub(crate) const ROWS_READY: usize = 3;

impl Document {
    /// Whether what is in `row` is in use where it is: it has the focus, is pressed or dragged from,
    /// opened a layer that is not gone yet or holds what `keep_row` names. Such a row stays built,
    /// laid out and its item's.
    pub fn row_in_use(&self, row: NodeId) -> bool {
        self.focus_is_within(row)
            || (self.keeps_row.iter()).any(|node| self.is_within(*node, row))
            || self.pointers.holds(&mut |node| self.is_within(node, row))
            || self
                .layer_state
                .holds(&mut |overlay| self.is_within(overlay, row))
    }

    /// Has the row that `node` is in stay its item's while `kept`.
    pub fn keep_row(&mut self, node: NodeId, kept: bool) {
        let arena = &self.arena;
        self.keeps_row
            .retain(|held| *held != node && arena.contains(*held));
        if kept {
            self.keeps_row.push(node);
        }
    }

    /// Lets go of what `row`, which no list shows, still has of the item it showed, before it is
    /// handed another: the pointer is over nothing in it, and to accessibility what it holds are
    /// other nodes.
    pub fn hand_on_row(&mut self, row: NodeId) {
        pointer::leave(self, &mut |document, node| document.is_within(node, row));
        let mut held = vec![row];
        while let Some(id) = held.pop() {
            if !self.arena.contains(id) {
                continue;
            }
            self.accessibility_tree.borrow_mut().forget(id, &self.arena);
            self.arena.renew(id);
            self.arena
                .get(id)
                .for_each_child(&mut |child| held.push(child));
        }
    }

    /// Asks for a frame of its own to make a row of `list` ready in, once nothing goes on.
    pub(crate) fn ready_rows(&mut self, list: NodeId) {
        if !self.rows_to_ready.contains(&list) {
            self.rows_to_ready.push(list);
        }
    }

    fn may_ready_rows(&self) -> bool {
        !self.rows_to_ready.is_empty()
            && self.animations.get() == 0
            && !self.pointers.pressed()
            && !self.dragging()
    }

    /// Makes one row ready in a frame that `ask_to_ready_rows` asked for, unless the frame was
    /// `busy` with something else; whether it did.
    pub(super) fn ready_a_row(&mut self, ctx: &Context, busy: bool) -> bool {
        if !self.readies_row || busy {
            return false;
        }
        self.readies_row = false;
        if !self.may_ready_rows() {
            return false;
        }
        let Some(list) = self.rows_to_ready.pop() else {
            return false;
        };
        if !self.arena.contains(list) || self.rects.get(&list).is_none() {
            return false;
        }
        let painter = ctx.window_painter(self.window_of(list));
        let more = crate::current::run_in(self, |document| {
            let mut element = document.arena.take(list);
            let more = element.build_ready(document, list, &painter);
            document.arena.put_back(list, element);
            more
        });
        if more {
            self.rows_to_ready.push(list);
        }
        true
    }

    /// Asks for the next frame where a row is left to make ready and nothing goes on, which the
    /// end of what does asks for. One that was asked for and was busy asks for no other, as that may
    /// be what keeps it busy (a list of the frames drawn).
    pub(super) fn ask_to_ready_rows(&mut self, ctx: &Context) {
        if !std::mem::take(&mut self.readies_row) && self.may_ready_rows() {
            self.readies_row = true;
            ctx.request_repaint();
        }
    }
}
