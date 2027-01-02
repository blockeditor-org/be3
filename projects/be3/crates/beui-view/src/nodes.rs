use std::hash::Hash;
use std::ops::Range;

use crate::contract::{Active, Backend};
use crate::reactive::NodeId;
use crate::types::{CaretHandle, Color, OffsetMove, Rect, ScrollPosition};

/// Sorts `nodes` into document order, the order focus and a screen reader go through them:
/// each before what it holds, and siblings in the order their parent places them, wherever
/// they were built. For parts that register with a root in whatever order they were built
/// (items for arrow keys and typeahead). Nodes not in the document go last, in the order
/// given.
pub fn sort_in_document_order(nodes: &mut [NodeId]) {
    Active::sort_in_document_order(nodes);
}

pub trait Inspect {
    fn api<A: Clone + 'static>(&self, node: NodeId) -> A;

    fn node_rect(&self, node: NodeId) -> Option<Rect>;

    fn is_overlay_open(&self, node: NodeId) -> bool;
}

pub trait TreeNode {
    fn exists(&self) -> bool;
    fn children(&self) -> Vec<NodeId>;
    fn focus(&self);
    fn focus_into(&self);
    fn focus_is_within(&self) -> bool;
    fn focus_pending_within(&self) -> bool;
    fn focusables_within(&self) -> Vec<NodeId>;
    /// Those of them that Tab stops at, which a disabled control is not.
    fn tab_stops_within(&self) -> Vec<NodeId>;
    /// Whether the row of a `VirtualList` that this is in stays built and its item's for this, as it
    /// does for the focus: where it holds something else of a person's, as a selection.
    fn keep_row(&self, kept: bool);
    fn raise_overlay(&self);
    fn close_overlay(&self);
    fn is_overlay_open(&self) -> bool;
    /// Brings this node, which someone goes to, into view in the scrolls around it, which show how
    /// they went there.
    fn reveal(&self);
    /// Brings the part of this node that `part` takes (fractions of its size, a list's slot)
    /// into view in the scrolls around it; a canvas around it reveals the whole node.
    fn reveal_part(&self, part: crate::types::Rect);
    /// Keeps this node in view as something else changes, such as the room there is or what is typed:
    /// as `reveal`, but at once.
    fn keep_in_view(&self);
    fn keep_part_in_view(&self, part: crate::types::Rect);
    fn first_offset_within(&self) -> Option<NodeId>;
    fn offset(&self) -> Option<f32>;
    fn scroll_position(&self) -> Option<ScrollPosition>;
    /// The position of the nearest vertical scroll around this node, not counting the node itself:
    /// what a page of what it holds is. On the HTML core only a scroll beui moves (one with
    /// stops) answers; the browser's own does not.
    fn enclosing_scroll(&self) -> Option<ScrollPosition>;
    /// The `Offset`s around this node, not counting the node itself, innermost first: up to the
    /// overlay it is in, which does not scroll with what is around it, or a browser's own scroll.
    fn offsets_around(&self) -> Vec<NodeId>;
    /// Moves this `Offset` to `value`, as `how` says.
    fn drive_offset(&self, value: f32, how: OffsetMove);
    /// Moves this `Offset` to its end, as `how` says.
    fn offset_to_end(&self, how: OffsetMove);
    fn on_steer(&self, handler: impl FnMut(()) + 'static);
    fn row_offset<K: Clone + Hash + Eq + 'static>(&self, key: &K) -> Option<f32>;
    fn texts_within(&self) -> Vec<NodeId>;
    fn text(&self) -> String;
    fn set_text_selection(&self, selection: Option<(Range<usize>, Color)>);
    fn set_text_selection_handles(&self, handles: Vec<(usize, CaretHandle, Color)>);
}

impl TreeNode for NodeId {
    fn exists(&self) -> bool {
        Active::node_exists(*self)
    }

    fn children(&self) -> Vec<NodeId> {
        Active::node_children(*self)
    }

    fn focus(&self) {
        Active::node_focus(*self);
    }

    fn focus_into(&self) {
        Active::node_focus_into(*self);
    }

    fn focus_is_within(&self) -> bool {
        Active::node_focus_is_within(*self)
    }

    fn focus_pending_within(&self) -> bool {
        Active::node_focus_pending_within(*self)
    }

    fn focusables_within(&self) -> Vec<NodeId> {
        Active::node_focusables_within(*self)
    }

    fn tab_stops_within(&self) -> Vec<NodeId> {
        Active::node_tab_stops_within(*self)
    }

    fn keep_row(&self, kept: bool) {
        Active::node_keep_row(*self, kept);
    }

    fn raise_overlay(&self) {
        Active::node_raise_overlay(*self);
    }

    fn close_overlay(&self) {
        Active::node_close_overlay(*self);
    }

    fn is_overlay_open(&self) -> bool {
        Active::node_is_overlay_open(*self)
    }

    fn reveal(&self) {
        Active::node_reveal(*self, None, OffsetMove::Jumps);
    }

    fn reveal_part(&self, part: crate::types::Rect) {
        Active::node_reveal(*self, Some(part), OffsetMove::Jumps);
    }

    fn keep_in_view(&self) {
        Active::node_reveal(*self, None, OffsetMove::Puts);
    }

    fn keep_part_in_view(&self, part: crate::types::Rect) {
        Active::node_reveal(*self, Some(part), OffsetMove::Puts);
    }

    fn first_offset_within(&self) -> Option<NodeId> {
        Active::node_first_offset_within(*self)
    }

    fn offset(&self) -> Option<f32> {
        Active::node_offset(*self)
    }

    fn scroll_position(&self) -> Option<ScrollPosition> {
        Active::node_scroll_position(*self)
    }

    fn enclosing_scroll(&self) -> Option<ScrollPosition> {
        Active::node_enclosing_scroll(*self)
    }

    fn offsets_around(&self) -> Vec<NodeId> {
        Active::node_offsets_around(*self)
    }

    fn drive_offset(&self, value: f32, how: OffsetMove) {
        Active::node_drive_offset(*self, value, how);
    }

    fn offset_to_end(&self, how: OffsetMove) {
        Active::node_offset_to_end(*self, how);
    }

    fn on_steer(&self, handler: impl FnMut(()) + 'static) {
        Active::node_on_steer(*self, handler);
    }

    fn row_offset<K: Clone + Hash + Eq + 'static>(&self, key: &K) -> Option<f32> {
        Active::node_row_offset(*self, key)
    }

    fn texts_within(&self) -> Vec<NodeId> {
        Active::node_texts_within(*self)
    }

    fn text(&self) -> String {
        Active::node_text(*self)
    }

    fn set_text_selection(&self, selection: Option<(Range<usize>, Color)>) {
        Active::node_set_text_selection(*self, selection);
    }

    fn set_text_selection_handles(&self, handles: Vec<(usize, CaretHandle, Color)>) {
        Active::node_set_text_selection_handles(*self, handles);
    }
}
