use beui_view::primitives::*;
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::ClipItem;

/// Takes pastes while the focus is anywhere in `children`, in the `formats` given, preferred
/// first: the view form of `on_paste`. A control becomes a paste target by being wrapped, as
/// `<OnPaste formats on_paste><Button … /></OnPaste>`; the nearest one that takes the clip's
/// format hears it.
#[component]
pub fn OnPaste(
    formats: Prop<Vec<String>>,
    on_paste: Callback<ClipItem>,
    children: Child,
) -> NodeId {
    let node = NodeRef::new();
    beui_view::reactive::on_paste(node, formats, move |pasted: ClipItem| on_paste.call(pasted));
    view! {
        <Frame @node_ref={&node}>{children}</Frame>
    }
}
