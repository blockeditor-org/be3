//! Drags between this app's document and what is outside it, on the document's drag board: a
//! carry of its own that can leave it (`Carry::leaves_as`) is handed to the host, which moves
//! it from then on, and what another editor drags over a view here is a carry of an `Arrival`,
//! which any drop site can take.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use crate::module::Shown;
use be_sdk::toolkit::{DragHeard, Toolkit};
use be_sdk::{DropAction, EditorInstanceId, StoredFile, ViewRef};
use be_sdk_api::ClipItem;
use be_sdk_api::clipboard::{Blocks, ClipBlock, ClipFormat, StoredFiles};
use be_sdk_api::shell_types::{DragEnd, DragOver, DragPointer, DragStart};
use be_sdk_beui_platform_api::Views;
use beui::drag::{CarriedClip, Carry, CarryId, DragPoint, Driver};
use beui::native::Document;
use beui::styled::{Leaving, drag_board};
use beui::{Modifiers, NodeId, PointerId, Pos2, Rect, WindowId};
use uuid::Uuid;

/// What another editor, or a program outside the host, drags over this app: the payload its
/// carry has here, which a drop site accepts by what it can read of it.
#[derive(Clone)]
pub struct Arrival(Rc<Arrived>);

struct Arrived {
    items: RefCell<Vec<ClipItem>>,
    action: Cell<DropAction>,
}

impl PartialEq for Arrival {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl Arrival {
    /// What is dragged as `F`, if it comes in that format.
    pub fn read<F: ClipFormat>(&self) -> Option<F> {
        self.0.items.borrow().iter().find_map(ClipItem::decode::<F>)
    }

    /// The blocks dragged, when that is what is dragged.
    pub fn blocks(&self) -> Option<Vec<ClipBlock>> {
        Some(self.read::<Blocks>()?.blocks)
    }

    /// The blocks dragged, for the editor of `block` to take: nothing when it is one of them,
    /// which cannot go into itself.
    pub fn blocks_into(&self, block: Uuid) -> Option<Vec<ClipBlock>> {
        let blocks = self.blocks()?;
        blocks
            .iter()
            .all(|dragged| dragged.id != block)
            .then_some(blocks)
    }

    /// The files dragged in from outside the host, stored for the editor, when that is what is
    /// dragged: none are named until they are dropped.
    pub fn files(&self) -> Option<Vec<StoredFile>> {
        let files = self.read::<StoredFiles>()?.files;
        // A file whose part does not decode is no file the host stored.
        Some(files.into_iter().filter_map(StoredFile::of).collect())
    }

    /// What dropping it does now, by the keys held.
    pub fn action(&self) -> DropAction {
        self.0.action.get()
    }

    fn update(&self, over: &DragOver) {
        if let Some(items) = &over.items {
            self.0.items.borrow_mut().clone_from(items);
        }
        self.0.action.set(over.action);
    }
}

/// A carry the host moves, of the editor `from`, and what it is out there.
struct Left {
    from: EditorInstanceId,
    carry: CarryId,
    clip: Rc<CarriedClip>,
}

/// The carries that cross the document's edge: one of its own the host moves, and one of
/// another editor's over it.
pub(crate) struct Drags {
    left: Rc<RefCell<Option<Left>>>,
    arrived: Option<(EditorInstanceId, CarryId, Arrival)>,
}

impl Drags {
    /// Hands each carry of `document`'s board that can leave it to the host of the view it was
    /// lifted in, once its pointer is over none of that editor's views; `view_in` finds a view by its
    /// window.
    pub(crate) fn of(
        document: &mut Document,
        views: Views,
        view_in: impl Fn(WindowId) -> Option<(ViewRef, Toolkit)> + 'static,
    ) -> Self {
        let left = Rc::new(RefCell::new(None));
        let leaves = Rc::clone(&left);
        beui::native::with_reactive_scope(document, || {
            drag_board().on_leave(move |leaving: Leaving| {
                let Some((view, toolkit)) = view_in(leaving.lifted.window) else {
                    return false;
                };
                let over = view_in(leaving.at.window).and_then(|(over, _)| views.view(over));
                if over.is_some_and(|over| {
                    over.id.instance == view.instance
                        && Rect::from_min_size(Pos2::ZERO, over.size).contains(leaving.at.pos)
                }) {
                    return false;
                }
                let Some(ratio) = views.view(view).map(|shown| shown.ratio) else {
                    return false;
                };
                let pointer = match leaving.at.pointer {
                    PointerId::Mouse => DragPointer::Mouse,
                    PointerId::Pen => DragPointer::Pen,
                    PointerId::Touch(finger) => DragPointer::Touch(finger),
                    PointerId::Keyboard | PointerId::Relayed | PointerId::Arriving => return false,
                };
                toolkit.drag(Some(DragStart {
                    view: view.view,
                    pointer,
                    items: leaving.clip.items.clone(),
                    label: leaving.clip.label.clone(),
                    rect: leaving.home.scaled(1.0 / ratio),
                    opens: leaving.clip.opens.is_some(),
                }));
                leaves.replace(Some(Left {
                    from: view.instance,
                    carry: leaving.id,
                    clip: Rc::clone(&leaving.clip),
                }));
                true
            });
        });
        Self {
            left,
            arrived: None,
        }
    }

    /// Puts down what is carried in or out of an editor that is not `open` any more.
    pub(crate) fn let_go_of_closed(
        &mut self,
        document: &mut Document,
        open: impl Fn(EditorInstanceId) -> bool,
    ) {
        let closed = |instance: &EditorInstanceId| !open(*instance);
        beui::native::with_reactive_scope(document, || {
            if let Some((_, carry, _)) = self.arrived.take_if(|(over, ..)| closed(over)) {
                drag_board().put_down(carry);
            }
            let left = self.left.borrow_mut().take_if(|left| closed(&left.from));
            if let Some(left) = left {
                drag_board().put_down(left.carry);
            }
        });
    }

    /// The carry of `instance` that the host moves.
    fn has_left(&self, instance: EditorInstanceId) -> Option<CarryId> {
        let left = self.left.borrow();
        let left = left.as_ref().filter(|left| left.from == instance);
        left.map(|left| left.carry)
    }

    /// Moves the carries as the host of `toolkit` said they were, in the view its `window_of` shows
    /// with its points to one of the host's, and answers what was dropped.
    pub(crate) fn hear(
        &mut self,
        document: &mut Document,
        instance: EditorInstanceId,
        toolkit: Toolkit,
        modifiers: Modifiers,
        window_of: impl Fn(ViewRef) -> Option<(WindowId, f32)>,
    ) {
        for heard in toolkit.take_drags() {
            beui::native::with_reactive_scope(document, || match heard {
                DragHeard::Over(Some(over)) => {
                    let view = ViewRef {
                        instance,
                        view: over.view,
                    };
                    let shown = window_of(view);
                    let (window, ratio) = shown.unwrap_or((WindowId::NOWHERE, 1.0));
                    let pos = Pos2::new(over.pos.x * ratio, over.pos.y * ratio);
                    let at = DragPoint::at(pos, modifiers).in_window(window);
                    let put = self.over(instance, &over, at);
                    if over.dropped {
                        toolkit.answer_drop(put.map(|rect| rect.scaled(1.0 / ratio)));
                    }
                }
                DragHeard::Over(None) => {
                    if self
                        .arrived
                        .as_ref()
                        .is_some_and(|(at, ..)| *at == instance)
                    {
                        self.arrived = None;
                        drag_board().release(PointerId::Arriving, true, &order_of);
                    } else if self.has_left(instance).is_some() {
                        let at = DragPoint::at(Pos2::ZERO, modifiers).in_window(WindowId::NOWHERE);
                        drag_board().track(at.by(PointerId::Relayed), &order_of);
                    }
                }
                DragHeard::Ended(end) => {
                    let left = self.left.borrow_mut().take_if(|left| left.from == instance);
                    let Some(Left { carry, clip, .. }) = left else {
                        return;
                    };
                    match end {
                        DragEnd::Taken => drag_board().taken(carry),
                        DragEnd::PutDown => drag_board().put_down(carry),
                        DragEnd::Opens(place) => {
                            drag_board().taken(carry);
                            if let Some(opens) = &clip.opens {
                                opens(place);
                            }
                        }
                    }
                }
            });
        }
    }

    /// Moves the carry dragged over `instance` to `at`, lifting it when it comes in, and lets go
    /// of it there when it is dropped: where it then rests, if a site took it.
    fn over(&mut self, instance: EditorInstanceId, over: &DragOver, at: DragPoint) -> Option<Rect> {
        let board = drag_board();
        let (carry, pointer) = match over.own {
            true => (self.has_left(instance)?, PointerId::Relayed),
            false => {
                if self
                    .arrived
                    .as_ref()
                    .is_some_and(|(at, ..)| *at != instance)
                {
                    self.arrived = None;
                    board.release(PointerId::Arriving, true, &order_of);
                }
                let carry = match &self.arrived {
                    Some((_, carry, arrival)) => {
                        arrival.update(over);
                        *carry
                    }
                    None => {
                        let arrival = Arrival(Rc::new(Arrived {
                            items: RefCell::new(over.items.clone().unwrap_or_default()),
                            action: Cell::new(over.action),
                        }));
                        let carry = Carry::new(arrival.clone()).item(Rect::ZERO);
                        let carry = board.lift(carry, at.by(PointerId::Arriving))?;
                        self.arrived = Some((instance, carry, arrival));
                        carry
                    }
                };
                (carry, PointerId::Arriving)
            }
        };
        board.track(at.by(pointer), &order_of);
        if !over.dropped {
            return None;
        }
        let put = board
            .frame(carry)
            .filter(|frame| frame.chosen.is_some())
            .map(|frame| frame.item);
        match over.own {
            true => drop(self.left.take()),
            false => self.arrived = None,
        }
        board.release(pointer, false, &order_of);
        put
    }

    /// Says, once the document drew, whether what is over each of `hosts`' editors is taken where
    /// it is, and that what one dragged out of itself is gone.
    pub(crate) fn tell(
        &self,
        document: &mut Document,
        editors: &[(EditorInstanceId, Rc<dyn Shown>)],
    ) {
        beui::native::with_reactive_scope(document, || {
            let board = drag_board();
            let taken = |carry| {
                board
                    .frame(carry)
                    .is_some_and(|frame| frame.chosen.is_some())
            };
            for (instance, shown) in editors {
                let toolkit = shown.toolkit();
                let left = self.has_left(*instance);
                let arrived = self.arrived.as_ref().filter(|(at, ..)| at == instance);
                toolkit.accept_drag(
                    left.is_some_and(taken) || arrived.is_some_and(|(_, carry, _)| taken(*carry)),
                );
                if left.is_some_and(|carry| !board.holds(carry)) {
                    self.left.take();
                    toolkit.drag(None);
                }
            }
        });
    }
}

/// Where the board's nodes are in what is painted, as the document tracks a pointer's carry.
fn order_of(node: NodeId) -> (Vec<usize>, WindowId) {
    beui::native::with_document(|document| (document.paint_order(node), document.window_of(node)))
}

#[cfg(test)]
mod tests;
