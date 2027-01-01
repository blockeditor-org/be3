pub(crate) mod actions;
pub(crate) mod animation;
pub(crate) mod canvas;
pub(crate) mod colors;
pub(crate) mod drag;
pub(crate) mod drawing;
pub(crate) mod files;
pub(crate) mod frame;
pub(crate) mod grid;
pub(crate) mod interactive;
pub(crate) mod layers;
pub(crate) mod list;
pub(crate) mod measure {
    pub(crate) use beui_core_html::measure::{
        TextGeometry, follow_window_rect, measure, measure_text, visible_rect, window_rect,
    };
}
pub(crate) mod nodes;
pub(crate) mod offset;
pub(crate) mod overlay;
pub(crate) mod painter {
    pub(crate) use beui_core_html::drawing::Painter;
    pub(crate) use beui_core_html::text_block::TextBlock;

    /// The browser lays text out in CSS pixels, whatever a display's scale.
    pub(crate) fn lay_out_text(
        text: &str,
        font: beui_types::FontId,
        layout: beui_types::TextLayout,
        _scale: f32,
    ) -> Option<TextBlock> {
        beui_core_html::text_block::lay_out_text(text, font, layout)
    }

    pub(crate) fn lay_out(
        _painter: &Painter,
        text: &str,
        font: beui_types::FontId,
        layout: beui_types::TextLayout,
    ) -> TextBlock {
        beui_core_html::text_block::lay_out_text(text, font, layout)
            .unwrap_or_else(|| TextBlock::empty(text, font, layout))
    }

    pub(crate) fn draw_text(
        painter: &Painter,
        origin: beui_types::Pos2,
        block: &TextBlock,
        color: beui_types::Color,
    ) {
        painter.draw_text(origin, block, color);
    }
}
pub(crate) mod portal;
pub(crate) mod reactive;
pub(crate) mod replica;
pub(crate) mod root;
pub(crate) mod selection;
pub(crate) mod text;
pub(crate) mod virtual_list;
pub(crate) mod window;

pub(crate) use beui_core_html::tree;
pub(crate) use window::{forget_window, placed_windows, request_window};

use crate::reactive::{Get, Prop, create_binding};

fn bind<T: Clone + 'static>(prop: Prop<T>, apply: impl Fn(T) + 'static) {
    match prop {
        Prop::Static(value) => apply(value),
        Prop::Dynamic(read) => {
            create_binding(move || apply(read.get()));
        }
    }
}

#[cfg(test)]
mod tests;

use crate::reactive::{NodeId, ReadSignal};
use crate::types::{CaretHandle, Color, Rect, ScrollPosition};
use std::hash::Hash;
use std::ops::Range;

/// The HTML core's side of [`crate::contract::Backend`].
pub(crate) struct Html;

impl crate::contract::Backend for Html {
    fn frame(props: crate::components::frame::FrameProps) -> beui_types::NodeId {
        frame::frame(props)
    }

    fn list(props: crate::components::list::ListProps) -> beui_types::NodeId {
        list::list(props)
    }

    fn spacer() -> beui_types::NodeId {
        list::spacer()
    }

    fn layers(props: crate::components::layers::LayersProps) -> beui_types::NodeId {
        layers::layers(props)
    }

    fn grid(props: crate::components::grid::GridProps) -> beui_types::NodeId {
        grid::grid(props)
    }

    fn offset(props: crate::components::offset::OffsetProps) -> beui_types::NodeId {
        offset::offset(props)
    }

    fn drawing(props: crate::components::drawing::DrawingProps) -> beui_types::NodeId {
        drawing::drawing(props)
    }

    fn text(props: crate::components::text::TextProps) -> beui_types::NodeId {
        text::text(props)
    }

    fn text_item(
        props: crate::components::text::TextItemProps,
    ) -> crate::components::text::TextItem {
        text::text_item(props)
    }

    fn canvas(props: crate::components::canvas::CanvasProps) -> beui_types::NodeId {
        canvas::canvas(props)
    }

    fn canvas_item(
        props: crate::components::canvas::CanvasItemProps,
    ) -> crate::components::canvas::CanvasItem {
        canvas::canvas_item(props)
    }

    fn virtual_list<K: Clone + std::hash::Hash + Eq + 'static>(
        props: crate::components::virtual_list::VirtualListProps<K>,
    ) -> beui_types::NodeId {
        virtual_list::virtual_list(props)
    }

    fn interactive(props: crate::components::interactive::InteractiveProps) -> beui_types::NodeId {
        interactive::interactive(props)
    }

    fn overlay(props: crate::components::overlay::OverlayProps) -> beui_types::NodeId {
        overlay::overlay(props)
    }

    fn portal(props: crate::components::portal::PortalProps) -> beui_types::NodeId {
        portal::portal(props)
    }

    fn replica(props: crate::components::replica::ReplicaProps) -> beui_types::NodeId {
        replica::replica(props)
    }

    fn root(props: crate::components::root::RootProps) -> crate::components::root::Root {
        root::root(props)
    }

    fn sort_in_document_order(nodes: &mut [beui_types::NodeId]) {
        nodes::sort_in_document_order(nodes);
    }

    fn set_layer_listener(listener: crate::reactive::Callback<crate::types::LayerReport, bool>) {
        beui_core_html::back::set_listener(listener);
    }

    fn set_wants_back(wants: bool) {
        beui_core_html::back::set_wants(wants);
    }

    fn open_layers() -> Vec<crate::types::OpenLayer> {
        beui_core_html::overlay::open_layer_facts()
    }

    fn layer_containing(node: NodeId) -> Option<NodeId> {
        beui_core_html::overlay::layer_containing(node)
    }

    fn layers_revision() -> ReadSignal<u64> {
        beui_core_html::overlay::layers_revision()
    }

    fn node_shown(node: NodeId) -> bool {
        beui_core_html::overlay::node_shown(node)
    }

    fn measure(node: NodeId) -> ReadSignal<Option<Rect>> {
        measure::measure(node)
    }

    fn window_rect(node: NodeId) -> Option<Rect> {
        measure::window_rect(node)
    }

    fn visible_rect(node: NodeId) -> Option<Rect> {
        measure::visible_rect(node)
    }

    fn follow_window_rect(node: NodeId) -> Option<Rect> {
        measure::follow_window_rect(node)
    }

    fn node_exists(node: NodeId) -> bool {
        nodes::exists(node)
    }

    fn node_children(node: NodeId) -> Vec<NodeId> {
        nodes::children(node)
    }

    fn node_focus(node: NodeId) {
        nodes::focus(node)
    }

    fn node_focus_into(node: NodeId) {
        nodes::focus_into(node)
    }

    fn node_keep_row(node: NodeId, kept: bool) {
        nodes::keep_row(node, kept)
    }

    fn node_focus_is_within(node: NodeId) -> bool {
        nodes::focus_is_within(node)
    }

    fn node_focus_pending_within(node: NodeId) -> bool {
        nodes::focus_pending_within(node)
    }

    fn node_focusables_within(node: NodeId) -> Vec<NodeId> {
        nodes::focusables_within(node)
    }

    fn node_tab_stops_within(node: NodeId) -> Vec<NodeId> {
        nodes::tab_stops_within(node)
    }

    fn node_raise_overlay(node: NodeId) {
        nodes::raise_overlay(node)
    }

    fn node_close_overlay(node: NodeId) {
        nodes::close_overlay(node)
    }

    fn node_is_overlay_open(node: NodeId) -> bool {
        nodes::is_overlay_open(node)
    }

    fn node_reveal(node: NodeId) {
        nodes::reveal(node)
    }

    fn node_reveal_part(node: NodeId, part: crate::types::Rect) {
        nodes::reveal_part(node, part)
    }

    fn node_first_offset_within(node: NodeId) -> Option<NodeId> {
        nodes::first_offset_within(node)
    }

    fn node_offset(node: NodeId) -> Option<f32> {
        nodes::offset(node)
    }

    fn node_scroll_position(node: NodeId) -> Option<ScrollPosition> {
        nodes::scroll_position(node)
    }

    fn node_enclosing_scroll(node: NodeId) -> Option<ScrollPosition> {
        nodes::enclosing_scroll(node)
    }

    fn node_offsets_around(node: NodeId) -> Vec<NodeId> {
        nodes::offsets_around(node)
    }

    fn node_drive_offset(node: NodeId, value: f32, holds: bool) {
        nodes::drive_offset(node, value, holds)
    }

    fn node_offset_to_end(node: NodeId) {
        nodes::offset_to_end(node)
    }

    fn node_on_steer(node: NodeId, handler: impl FnMut(()) + 'static) {
        nodes::on_steer(node, handler)
    }

    fn node_row_offset<K: Clone + Hash + Eq + 'static>(node: NodeId, key: &K) -> Option<f32> {
        nodes::row_offset(node, key)
    }

    fn node_texts_within(node: NodeId) -> Vec<NodeId> {
        nodes::texts_within(node)
    }

    fn node_text(node: NodeId) -> String {
        nodes::text(node)
    }

    fn node_set_text_selection(node: NodeId, selection: Option<(Range<usize>, Color)>) {
        nodes::set_text_selection(node, selection)
    }

    fn node_set_text_selection_handles(node: NodeId, handles: Vec<(usize, CaretHandle, Color)>) {
        nodes::set_text_selection_handles(node, handles)
    }
}
