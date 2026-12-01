pub(crate) mod actions;
pub(crate) mod animation;
pub(crate) mod canvas;
pub(crate) mod colors;
pub(crate) mod drag;
pub(crate) mod drawing;
pub(crate) mod escape;
pub(crate) mod files;
pub(crate) mod frame;
pub(crate) mod grid;
pub(crate) mod interactive;
pub(crate) mod layers;
pub(crate) mod list;
pub(crate) mod measure {
    pub(crate) use beui_core_html::measure::{TextGeometry, measure, measure_text, scrolled_by};
}
pub(crate) mod nodes;
pub(crate) mod offset;
pub(crate) mod overlay;
pub(crate) mod painter {
    pub(crate) use beui_core_html::drawing::Painter;
    pub(crate) use beui_core_html::text_block::{TextBlock, lay_out_text};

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
pub(crate) mod selectable;
pub(crate) mod text;
pub(crate) mod virtual_list;
pub(crate) mod window;

pub(crate) use beui_core_html::tree;
pub(crate) use interactive::interactive;
pub(crate) use overlay::overlay;
pub(crate) use window::{placed_windows, request_window};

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

/// The HTML core's side of [`crate::contract::Core`].
pub(crate) struct Html;

impl crate::contract::Core for Html {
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
}
