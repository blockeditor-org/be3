//! Text selection as mechanisms, for unstyled's `Selectable`. Natively a selection spans the
//! text nodes under a region and the rows of long lists that register (`SelectableRows`), which
//! the selection draws itself; on the web it is the browser's own selection over a region the
//! browser may select in. Each core answers what it has and nothing for the rest, so a
//! component picks by `CORE`.

use std::any::Any;
use std::fmt;
use std::rc::Rc;

use crate::types::{NodeId, Pos2};

trait AnyKey {
    fn as_any(&self) -> &dyn Any;
    fn same(&self, other: &dyn Any) -> bool;
}

impl<K: PartialEq + 'static> AnyKey for K {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn same(&self, other: &dyn Any) -> bool {
        other.downcast_ref::<K>().is_some_and(|other| other == self)
    }
}

#[derive(Clone)]
pub struct RowKey(Rc<dyn AnyKey>);

impl RowKey {
    pub fn new<K: PartialEq + 'static>(key: K) -> Self {
        Self(Rc::new(key))
    }

    pub fn get<K: 'static>(&self) -> Option<&K> {
        self.0.as_any().downcast_ref::<K>()
    }
}

impl PartialEq for RowKey {
    fn eq(&self, other: &Self) -> bool {
        self.0.same(other.0.as_any())
    }
}

impl fmt::Debug for RowKey {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("RowKey")
    }
}

pub trait SelectableRows {
    fn count(&self) -> usize;
    fn key_at(&self, index: usize) -> Option<RowKey>;
    fn index_of(&self, key: &RowKey) -> Option<usize>;
    fn shown(&self) -> Vec<(RowKey, NodeId)>;
    fn text(&self, key: &RowKey) -> Option<String>;
    fn watch(&self, watcher: &Rc<dyn RowWatcher>);
}

/// Hears what a long list's rows did. Facts only: what a selection does about them (where an
/// end in a row that went moves to) is the selection's.
pub trait RowWatcher {
    fn row_shown(&self, list: NodeId, row: NodeId, key: RowKey);
    /// The list's keys changed; `previous` is the order they were in.
    fn keys_changed(&self, list: NodeId, previous: &[RowKey]);
}

#[derive(Clone)]
pub enum SelectionItem {
    Text(NodeId),
    Rows(NodeId, Rc<dyn SelectableRows>),
}

/// Where a drag past a scroll's edge went: the point brought inside it, and whether the scroll
/// moved toward it.
pub struct Beyond {
    pub inside: Pos2,
    pub scrolled: bool,
}

/// A long list registers its rows here natively, so a selection spans the rows it has not built.
#[cfg(not(beui_html))]
pub(crate) fn register_rows(list: NodeId, rows: Rc<dyn SelectableRows>) {
    crate::core::selection::register_rows(list, rows);
}

#[cfg(not(beui_html))]
pub(crate) fn unregister_rows(list: NodeId) {
    crate::core::selection::unregister_rows(list);
}

/// The rows a long list under `list` registered, natively; none on the web.
pub fn rows_of(list: NodeId) -> Option<Rc<dyn SelectableRows>> {
    crate::core::selection::rows_of(list)
}

/// What a selection under `root` spans, in document order: shown text nodes, wherever they are
/// scrolled to, and long lists.
pub fn selection_items(root: NodeId) -> Vec<SelectionItem> {
    crate::core::selection::selection_items(root)
}

/// Whether `first` and `second` are on one line by how what holds both lays them out: for texts
/// scrolled so far out of view that they have no place to compare.
pub fn side_by_side(first: NodeId, second: NodeId) -> bool {
    crate::core::selection::side_by_side(first, second)
}

/// The text nodes under `root`, in document order.
pub fn texts_under(root: NodeId) -> Vec<NodeId> {
    crate::core::selection::texts_under(root)
}

/// Scrolls the vertical scroll around `node` toward `pos` past its edge, by `rate` of how far
/// past it is.
pub fn scroll_toward(node: NodeId, pos: Pos2, rate: f32) -> Beyond {
    crate::core::selection::scroll_toward(node, pos, rate)
}

/// The text the browser has selected in `region`; empty natively.
pub fn browser_selected_text(region: NodeId) -> String {
    crate::core::selection::browser_selected_text(region)
}

/// Has the browser select everything in `region`; nothing natively.
pub fn browser_select_all(region: NodeId) {
    crate::core::selection::browser_select_all(region);
}

/// `children` wrapped in a region the browser may select text in, on the web; `children`
/// themselves natively.
pub fn browser_selection_region(children: NodeId) -> NodeId {
    crate::core::selection::browser_selection_region(children)
}
