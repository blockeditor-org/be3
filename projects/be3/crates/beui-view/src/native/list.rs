use crate::components::list::ListProps;
use crate::native::reactive::bind_prop;
use beui_core::current::with_document;
use beui_core::document::Document;
use beui_types::{Direction, NodeId};

pub(crate) fn list(props: ListProps) -> NodeId {
    let ListProps {
        direction,
        align,
        justify,
        wrap,
        spacing,
        children,
    } = props;
    let list = with_document(|document| document.create_list(Direction::Vertical, 0.0));
    bind_prop(list, direction, Document::set_list_direction);
    bind_prop(list, align, Document::set_list_align);
    bind_prop(list, justify, Document::set_list_justify);
    bind_prop(list, wrap, Document::set_list_wrap);
    bind_prop(list, spacing, Document::set_list_spacing);
    children.mount(list);
    list.id()
}

pub(crate) fn spacer() -> NodeId {
    with_document(Document::create_frame).id()
}
