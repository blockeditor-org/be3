use crate::components::list::ListProps;
use crate::reactive::Get;
use crate::reactive::create_binding;
use beui_core::current::with_document;
use beui_core::document::Document;
use beui_types::NodeId;

pub(crate) fn list(props: ListProps) -> NodeId {
    let ListProps {
        direction,
        align,
        justify,
        wrap,
        spacing,
        children,
    } = props;
    let first = direction.get_untracked();
    let list = with_document(|document| document.create_list(first, 0.0));
    create_binding(move || {
        let direction = direction.get();
        with_document(|document| document.set_list_direction(list, direction))
    });
    create_binding(move || {
        let align = align.get();
        with_document(|document| document.set_list_align(list, align))
    });
    create_binding(move || {
        let justify = justify.get();
        with_document(|document| document.set_list_justify(list, justify))
    });
    create_binding(move || {
        let wrap = wrap.get();
        with_document(|document| document.set_list_wrap(list, wrap))
    });
    create_binding(move || {
        let spacing = spacing.get();
        with_document(|document| document.set_list_spacing(list, spacing))
    });
    children.mount(list);
    list.id()
}

pub(crate) fn spacer() -> NodeId {
    with_document(Document::create_frame).id()
}
