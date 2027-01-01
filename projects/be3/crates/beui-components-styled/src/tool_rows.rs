use std::hash::Hash;

use beui_components_unstyled::{self as unstyled, ItemMenu, MenuItem, PopupHandle, ToolRowHandle};
use beui_view::reactive::NodeId;
use beui_view::reactive::*;

use crate::context_menu::MenuFace;
use crate::frame::{Frame, Radius};
use crate::material::PanelFace;
use crate::place::{AtPlace, Place};
use crate::search_list::highlight;
use crate::tokens::{Padding, Space};

const PADDING: Padding = Padding::symmetric(Space::Md, Space::Xs2);
const TOOLS_PADDING: Padding = Padding::all(Space::Xs);
/// How far the tools hang over the row's top, and how far in from its end.
const OVERHANG: Space = Space::Xl2;
const INSET: Space = Space::Md;

/// A row of `ToolRows` ([`unstyled::ToolRow`]): while the mouse is over it or the keyboard in it,
/// it is filled quietly and its `tools`, a `Toolbar` in a small bar, hang over its top end corner.
/// `menu` is the same for a finger held on it, which opens it as a sheet, and for a secondary
/// press.
#[component]
pub fn ToolRow<K>(
    item_key: K,
    /// What the row says, to assistive technology.
    label: Prop<String>,
    #[prop(default = true)] acts: Prop<bool>,
    menu: BuildFn<Children<MenuItem>>,
    tools: BuildFn<NodeId>,
    children: Child,
) -> NodeId
where
    K: Clone + Eq + Hash + 'static,
{
    view! {
        <unstyled::ToolRow
            item_key
            label
            acts
            overhang={OVERHANG.px()}
            inset={INSET.px()}
            menu={ItemMenu::new(move || menu.call())}
            popup={|popup: PopupHandle| view! {
                <MenuFace popup />
            }}
            tools={move || view! {
                <PanelFace radius=Radius::Control padding=TOOLS_PADDING>
                    <AtPlace place=Place::Row>{tools.call()}</AtPlace>
                </PanelFace>
            }}
        >|row: ToolRowHandle|
            <Frame
                fill={move || highlight(row.shown.get())}
                radius=Radius::Row
                focus={row.focused}
                padding=PADDING
            >
                {children}
            </Frame>
        </unstyled::ToolRow>
    }
}
