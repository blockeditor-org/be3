use crate::components::offset::OffsetProps;
use crate::reactive::Get;
use crate::reactive::create_effect;
use beui_core::current::with_document;
use beui_types::NodeId;

pub(crate) fn offset(props: OffsetProps) -> NodeId {
    let OffsetProps {
        offset,
        direction,
        fit,
        follow_end,
        insets,
        from,
        on_change,
        children,
    } = props;
    let node = with_document(|document| {
        let node = document.create_offset(children);
        document.set_offset_fits(node, fit);
        document.set_offset_on_change(node, move |position| on_change.call(position));
        node
    });
    create_effect(move || {
        let direction = direction.get();
        with_document(|document| document.set_offset_direction(node, direction))
    });
    create_effect(move || {
        let follows = follow_end.get();
        with_document(|document| document.set_offset_follows_end(node, follows))
    });
    create_effect(move || {
        let insets = insets.get();
        with_document(|document| document.set_offset_insets(node, insets))
    });
    create_effect(move || {
        let from = from.get();
        with_document(|document| document.set_offset_from(node, from))
    });
    create_effect(move || {
        let offset = offset.get();
        with_document(|document| document.set_offset_value(node, offset))
    });
    node.id()
}
