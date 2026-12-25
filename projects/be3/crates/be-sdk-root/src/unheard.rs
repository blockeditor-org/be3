use std::cell::RefCell;
use std::rc::Rc;

use be_sdk_api::shell_types::DragOver;
use be_wasm_ops::ids::BlockId;

/// What an editor is yet to hear of a drag that came over it, while the stack is asked by which
/// ids it knows the blocks dragged: where the drag is by now, with what it said is dragged as it
/// came. Its clones are one, held by the view and by the task that asks.
#[derive(Clone, Default)]
pub(crate) struct Unheard(Rc<RefCell<Option<DragOver>>>);

impl Unheard {
    /// Holds `drag`, the first the editor is to hear, until `named`: the blocks its items name.
    pub(crate) fn enter(&self, drag: DragOver) -> Vec<BlockId> {
        let refs = drag.items.iter().flatten().flat_map(|item| &item.refs);
        let blocks = refs.map(|block| block.into_bytes()).collect();
        *self.0.borrow_mut() = Some(drag);
        blocks
    }

    /// What the editor hears once it is known by which ids it knows the blocks `enter` gave, in
    /// their order; none once the drag left it.
    pub(crate) fn named(&self, known: Vec<BlockId>) -> Option<DragOver> {
        let mut drag = self.0.borrow_mut().take()?;
        let items = drag.items.iter_mut().flatten();
        for (block, known) in items.flat_map(|item| &mut item.refs).zip(known) {
            *block = uuid::Uuid::from_bytes(known);
        }
        Some(drag)
    }

    /// What the editor hears now that the drag moved to `drag`: nothing while it is yet to hear
    /// what is dragged.
    pub(crate) fn moved(&self, drag: DragOver) -> Option<DragOver> {
        match &mut *self.0.borrow_mut() {
            Some(unheard) => {
                let items = unheard.items.take();
                *unheard = DragOver { items, ..drag };
                None
            }
            None => Some(drag),
        }
    }

    /// Forgets the drag, which left the editor or was given up: whether the editor heard of it.
    pub(crate) fn left(&self) -> bool {
        self.0.borrow_mut().take().is_none()
    }
}

#[cfg(test)]
mod tests;
