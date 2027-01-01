use std::hash::Hash;
use std::ops::Range;

use beui_core::base::offset::OffsetNode;
use beui_core::base::overlay::OverlayNode;
use beui_core::base::text::TextNode;
use beui_core::document::Document;
use beui_core::node::NodeOf;
use beui_tree::reactive::{Binding, Callback, Get, Memo, ReadSignal, Trigger, create_memo};
use beui_types::CaretHandle;
use beui_types::Color;
use beui_types::NodeId;
use beui_types::{OffsetMove, ScrollPosition};
use beui_types::WindowId;
use beui_types::{MainPointer, PreferenceLayer, Preferences, TextScale};
use beui_types::{Pos2, Rect};
use beui_types::{PreferenceLayers, PreferenceSource};

use beui_core::current::{try_with_document, with_document};

impl crate::nodes::Inspect for Document {
    fn api<A: Clone + 'static>(&self, node: NodeId) -> A {
        Document::api::<A>(self, node)
    }

    fn node_rect(&self, node: NodeId) -> Option<Rect> {
        Document::node_rect(self, node)
    }

    fn is_overlay_open(&self, node: NodeId) -> bool {
        Document::is_overlay_open(self, node)
    }
}

fn offset_node(document: &Document, node: NodeId) -> Option<NodeOf<OffsetNode>> {
    document.arena.kind_of::<OffsetNode>(node)
}

fn text_node(document: &Document, node: NodeId) -> Option<NodeOf<TextNode>> {
    document.arena.kind_of::<TextNode>(node)
}

pub(crate) fn exists(node: NodeId) -> bool {
    with_document(|document| document.contains(node))
}

pub(crate) fn children(node: NodeId) -> Vec<NodeId> {
    with_document(|document| match document.contains(node) {
        true => document.children(node),
        false => Vec::new(),
    })
}

pub(crate) fn focus(node: NodeId) {
    with_document(|document| document.focus_focusable(node));
}

pub(crate) fn keep_row(node: NodeId, kept: bool) {
    with_document(|document| document.keep_row(node, kept));
}

pub(crate) fn focus_into(node: NodeId) {
    with_document(|document| document.focus_into(node));
}

pub(crate) fn focus_is_within(node: NodeId) -> bool {
    with_document(|document| document.focus_is_within(node))
}

pub(crate) fn focus_pending_within(node: NodeId) -> bool {
    with_document(|document| document.focus_pending_within(node))
}

pub(crate) fn focusables_within(node: NodeId) -> Vec<NodeId> {
    with_document(|document| document.focusables_within(node))
}

pub(crate) fn tab_stops_within(node: NodeId) -> Vec<NodeId> {
    with_document(|document| document.tab_stops_within(node))
}

pub(crate) fn raise_overlay(node: NodeId) {
    with_document(|document| document.raise_overlay(node));
}

pub(crate) fn close_overlay(node: NodeId) {
    try_with_document(|document| {
        if let Some(overlay) = document.arena.kind_of::<OverlayNode>(node) {
            document.close_overlay(overlay);
        }
    });
}

pub(crate) fn is_overlay_open(node: NodeId) -> bool {
    with_document(|document| document.is_overlay_open(node))
}

pub(crate) fn reveal(node: NodeId) {
    with_document(|document| document.reveal_node(node));
}

pub(crate) fn reveal_part(node: NodeId, part: crate::types::Rect) {
    with_document(|document| document.reveal_part(node, part));
}

pub(crate) fn first_offset_within(node: NodeId) -> Option<NodeId> {
    with_document(|document| match document.contains(node) {
        true => document.first_offset_within(node).map(NodeOf::id),
        false => None,
    })
}

pub(crate) fn offset(node: NodeId) -> Option<f32> {
    with_document(|document| Some(document.offset_value(offset_node(document, node)?)))
}

pub(crate) fn scroll_position(node: NodeId) -> Option<ScrollPosition> {
    with_document(|document| document.offset_position(offset_node(document, node)?))
}

pub(crate) fn enclosing_scroll(node: NodeId) -> Option<ScrollPosition> {
    with_document(|document| match document.contains(node) {
        true => document.enclosing_scroll(node),
        false => None,
    })
}

pub(crate) fn offsets_around(node: NodeId) -> Vec<NodeId> {
    with_document(|document| match document.contains(node) {
        true => document.offsets_around(node),
        false => Vec::new(),
    })
}

pub(crate) fn drive_offset(node: NodeId, value: f32, how: OffsetMove) {
    with_document(|document| {
        if let Some(offset) = offset_node(document, node) {
            document.drive_offset(offset, value, how);
        }
    });
}

pub(crate) fn offset_to_end(node: NodeId, how: OffsetMove) {
    with_document(|document| {
        if let Some(offset) = offset_node(document, node) {
            document.offset_to_end(offset, how);
        }
    });
}

pub(crate) fn on_steer(node: NodeId, handler: impl FnMut(()) + 'static) {
    with_document(|document| {
        if let Some(offset) = offset_node(document, node) {
            document.set_offset_on_steer(offset, handler);
        }
    });
}

pub(crate) fn row_offset<K: Clone + Hash + Eq + 'static>(node: NodeId, key: &K) -> Option<f32> {
    try_with_document(|document| document.virtual_list_offset::<K>(node, key)).flatten()
}

pub(crate) fn texts_within(node: NodeId) -> Vec<NodeId> {
    with_document(|document| document.texts_within(node))
        .into_iter()
        .map(NodeOf::id)
        .collect()
}

pub(crate) fn text(node: NodeId) -> String {
    with_document(|document| {
        text_node(document, node).map_or_else(String::new, |text| document.text(text).to_owned())
    })
}

pub(crate) fn set_text_selection(node: NodeId, selection: Option<(Range<usize>, Color)>) {
    with_document(|document| {
        if let Some(text) = text_node(document, node) {
            document.set_text_selection(text, selection);
        }
    });
}

pub(crate) fn set_text_selection_handles(node: NodeId, handles: Vec<(usize, CaretHandle, Color)>) {
    with_document(|document| {
        if let Some(text) = text_node(document, node) {
            document.set_text_selection_handles(text, handles);
        }
    });
}

pub(crate) fn opener_of(node: NodeId) -> NodeId {
    with_document(|document| document.opener_of(node))
}

pub(crate) fn window_of(node: NodeId) -> WindowId {
    with_document(|document| document.window_of(node))
}

pub(crate) fn focused_node() -> Option<NodeId> {
    with_document(|document| document.input().focused())
}

pub(crate) fn kept_focus_within(root: NodeId) -> Option<NodeId> {
    with_document(|document| document.kept_focus_within(root))
}

pub(crate) fn set_focus(node: Option<NodeId>) {
    with_document(|document| document.update_focus(node));
}

pub(crate) fn focus_ancestry() -> Vec<NodeId> {
    with_document(|document| document.focus_ancestry())
}

pub(crate) fn stacked_at(nodes: &[NodeId], window: WindowId, pos: Pos2) -> Vec<NodeId> {
    with_document(|document| {
        let layers = document.layers();
        let mut placed: Vec<(usize, NodeId)> = nodes
            .iter()
            .filter(|node| document.window_of(**node) == window)
            .filter_map(|node| Some((document.layer_of(&layers, *node)?, *node)))
            .collect();
        placed.sort_by_key(|(layer, _)| std::cmp::Reverse(*layer));
        let foreign = (1..layers.len()).rev().find(|index| {
            layers[*index].window == window
                && !placed.iter().any(|(layer, _)| layer == index)
                && document
                    .layer_covers(&layers[*index])
                    .iter()
                    .any(|cover| cover.contains(pos))
        });
        placed
            .into_iter()
            .filter(|(layer, _)| foreign.is_none_or(|foreign| *layer > foreign))
            .map(|(_, node)| node)
            .collect()
    })
}

pub(crate) fn tree_local<T: Clone + 'static>(make: impl FnOnce() -> T) -> T {
    if let Some(held) = with_document(|document| document.extension::<T>()) {
        return held;
    }
    let scope = with_document(|document| document.reactive_scope().context());
    let made = scope.run(make);
    with_document(|document| match document.extension::<T>() {
        Some(held) => held,
        None => {
            document.insert_extension(made.clone());
            made
        }
    })
}

pub(crate) fn use_preferences() -> Memo<Preferences> {
    let (theme, motion, canvas_touch, text_scale, pointer) = with_document(|document| {
        (
            document.preferences().watch_theme(),
            document.preferences().watch_motion(),
            document.preferences().watch_canvas_touch(),
            document.preferences().watch_text_scale(),
            document.preferences().watch_main_pointer(),
        )
    });
    create_memo(move || Preferences {
        theme: theme.get(),
        motion: motion.get(),
        canvas_touch: canvas_touch.get(),
        text_scale: text_scale.get(),
        pointer: pointer.get(),
    })
}

pub(crate) fn use_main_pointer() -> ReadSignal<MainPointer> {
    with_document(|document| document.preferences().watch_main_pointer())
}

pub(crate) fn use_text_scale() -> ReadSignal<TextScale> {
    with_document(|document| document.preferences().watch_text_scale())
}

pub(crate) fn use_preference_layers() -> ReadSignal<PreferenceLayers> {
    with_document(|document| document.preferences().watch_layers())
}

pub(crate) fn use_preference_layer(source: PreferenceSource) -> Binding<PreferenceLayer> {
    let layers = use_preference_layers();
    Binding::new(
        create_memo(move || layers.get().layer(source)),
        Callback::new(move |layer: PreferenceLayer| {
            with_document(|document| {
                if let Some(context) = document.context() {
                    context.preferences().set_layer(source, layer);
                }
            });
        }),
    )
}

pub(crate) fn use_font_changes() -> Trigger {
    with_document(|document| document.watch_context())
}

pub(crate) fn sort_in_document_order(nodes: &mut [NodeId]) {
    with_document(|document| document.sort_in_document_order(nodes));
}
