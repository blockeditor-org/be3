use be_lib_stable_hash::HashMap;
use std::cell::RefCell;
use std::rc::Rc;

use beui_core::base::grid::GridNode;
use beui_core::base::list::ListNode;
use beui_core::base::offset::OffsetNode;
use beui_core::base::text::TextNode;
use beui_types::Direction;
use beui_types::NodeId;
use beui_types::{Pos2, Rect};

use crate::core::nodes::tree_local;
use beui_core::current::with_document;

use crate::selection::{Beyond, SelectableRows, SelectionItem};

type Lists = Rc<RefCell<HashMap<NodeId, Rc<dyn SelectableRows>>>>;

#[derive(Clone, Default)]
struct Registry(Lists);

fn registry() -> Lists {
    tree_local(Registry::default).0
}

pub(crate) fn register_rows(list: NodeId, rows: Rc<dyn SelectableRows>) {
    registry().borrow_mut().insert(list, rows);
}

pub(crate) fn unregister_rows(list: NodeId) {
    if let Some(lists) = beui_core::current::try_with_document(|document| {
        document.extension::<Registry>().map(|registry| registry.0)
    })
    .flatten()
    {
        lists.borrow_mut().remove(&list);
    }
}

pub(crate) fn rows_of(list: NodeId) -> Option<Rc<dyn SelectableRows>> {
    registry().borrow().get(&list).cloned()
}

pub(crate) fn selection_items(root: NodeId) -> Vec<SelectionItem> {
    let lists = registry();
    let lists = lists.borrow();
    with_document(|document| {
        let mut found = Vec::new();
        // Each node with whether it lies in something culled, whose content has no place while
        // it is far from the view but is shown all the same.
        let mut pending = vec![(root, false)];
        while let Some((id, culled)) = pending.pop() {
            if !document.arena.contains(id)
                || document.arena.taken(id)
                || (!culled && document.node_rect(id).is_none())
            {
                continue;
            }
            if let Some(rows) = lists.get(&id) {
                found.push(SelectionItem::Rows(id, Rc::clone(rows)));
                continue;
            }
            if let Some(text) = document.arena.kind_of::<TextNode>(id) {
                if !document.text(text).is_empty() {
                    found.push(SelectionItem::Text(id));
                }
                continue;
            }
            let culled = culled || document.is_culled(id);
            let children = document.arena.get(id).children().into_iter().rev();
            pending.extend(children.map(|child| (child, culled)));
        }
        found
    })
}

pub(crate) fn side_by_side(first: NodeId, second: NodeId) -> bool {
    with_document(|document| {
        let line = |node: NodeId| {
            std::iter::successors(Some(node), |node| document.arena.parent(*node))
                .collect::<Vec<_>>()
        };
        let (first, second) = (line(first), line(second));
        let shared = first
            .iter()
            .rev()
            .zip(second.iter().rev())
            .take_while(|(first, second)| first == second)
            .count();
        // The nearest node holding both, and the child of it that holds each.
        let below = |line: &[NodeId]| {
            let at = line.len().checked_sub(shared + 1)?;
            Some((*line.get(at + 1)?, line[at]))
        };
        let (Some((holder, first)), Some((_, second))) = (below(&first), below(&second)) else {
            return false;
        };
        if let Some(list) = document.arena.kind_of::<ListNode>(holder) {
            let list = document.arena.get_as::<ListNode>(list);
            return list.direction == Direction::Horizontal && !list.wrap;
        }
        document
            .arena
            .kind_of::<GridNode>(holder)
            .is_some_and(|grid| {
                let grid = document.arena.get_as::<GridNode>(grid);
                grid.row_of(first) == grid.row_of(second)
            })
    })
}

pub(crate) fn texts_under(root: NodeId) -> Vec<NodeId> {
    with_document(|document| {
        let mut found = Vec::new();
        let mut pending = vec![root];
        while let Some(id) = pending.pop() {
            if !document.arena.contains(id) || document.arena.taken(id) {
                continue;
            }
            if document.arena.kind_of::<TextNode>(id).is_some() {
                found.push(id);
                continue;
            }
            pending.extend(document.arena.get(id).children().into_iter().rev());
        }
        found
    })
}

pub(crate) fn scroll_toward(node: NodeId, pos: Pos2, rate: f32) -> Beyond {
    with_document(|document| {
        let mut current = document.arena.parent(node);
        let offset = loop {
            let Some(id) = current else {
                return Beyond {
                    inside: pos,
                    scrolled: false,
                };
            };
            if let Some(offset) = document.arena.kind_of::<OffsetNode>(id)
                && document.arena.get_as::<OffsetNode>(offset).direction == Direction::Vertical
            {
                break offset;
            }
            current = document.arena.parent(id);
        };
        let (Some(rect), Some(position)) =
            (document.node_rect(offset), document.offset_position(offset))
        else {
            return Beyond {
                inside: pos,
                scrolled: false,
            };
        };
        let (top, bottom) = edges(rect);
        let past = match pos.y {
            y if y < top => y - top,
            y if y > bottom => y - bottom,
            _ => 0.0,
        };
        let inside = Pos2::new(pos.x, pos.y.clamp(top, bottom));
        if past == 0.0 {
            return Beyond {
                inside,
                scrolled: false,
            };
        }
        let current = document.offset_value(offset);
        let wanted = (current + past * rate).clamp(0.0, position.max_offset());
        if wanted != current {
            document.set_offset_value(offset, wanted);
        }
        Beyond {
            inside,
            scrolled: wanted != current,
        }
    })
}

fn edges(rect: Rect) -> (f32, f32) {
    (rect.top(), (rect.bottom() - 1.0).max(rect.top()))
}

/// The browser's selection: none natively, where `Selectable` draws its own.
pub(crate) fn browser_selected_text(_region: NodeId) -> String {
    String::new()
}

pub(crate) fn browser_select_all(_region: NodeId) {}

pub(crate) fn browser_selection_region(children: NodeId) -> NodeId {
    children
}
