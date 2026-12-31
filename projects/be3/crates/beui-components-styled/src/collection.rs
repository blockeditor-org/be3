//! The faces of unstyled's `Collection`: [`Collection`] with a [`CollectionTree`], a
//! [`CollectionGrid`], a [`CollectionList`] or a [`CollectionTable`] in it.

use std::hash::Hash;

use crate::context_menu::MenuFace;
use crate::frame::{Border, ColorRole, Frame, Radius};
use crate::list::List;
use crate::state_shade::StateShade;
use crate::text::{Icon, Text, TextColor, TextSize, TextStyle, provide_text_style};
use crate::text_area::{FieldText, text_area_geometry};
use crate::text_input::FieldFace;
use crate::theme::{use_tap_room, use_theme};
use crate::tokens::{Movement, Padding, Size, Space, Stroke};
use crate::tooltip::Tooltip;
use beui_components_unstyled as unstyled;
use beui_components_unstyled::{
    ButtonHandle, CollectionEntryHandle, CollectionItem, CollectionSelectionHandle, ItemMenu,
    PopupHandle, TextInputHandle, TextRowHandle,
};
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::icons::ICON_ELLIPSIS;
use beui_view::types::{Align, Direction, TextAlign};

mod grid;
mod groups;
mod list;
mod selection;
mod table;
mod tree;

pub use grid::CollectionGrid;
pub use groups::CollectionGroups;
pub use list::CollectionList;
use selection::SelectionBar;
pub use table::{CollectionCell, CollectionTable};
pub use tree::{CollectionTree, TreeSize, use_tree_size};

const OUTLINE_WIDTH: Stroke = Stroke::Hairline;

/// Items addressed by their keys, which a [`CollectionTree`], a [`CollectionGrid`], a
/// [`CollectionList`], [`CollectionGroups`] or a [`CollectionTable`] in it shows: unstyled's
/// `Collection`, which says how they are selected in and opened, with menus, and entries that glide
/// aside for what is carried over them. A name is edited in the entry, and an entry that what is carried would drop into is
/// outlined. While a finger selects several, a bar beneath them says how many and has their menu.
#[component]
pub fn Collection<K>(
    #[prop(default = ComponentRef::new())] api: ComponentRef<unstyled::CollectionApi<K>>,
    #[prop(default = String::new())] label: Prop<String>,
    item: Func<K, CollectionItem>,
    #[prop(default = None)] current: Prop<Option<K>>,
    #[prop(default = None)] highlighted: Prop<Option<K>>,
    #[prop(default = None)] editing: Prop<Option<K>>,
    menu: Option<Func<K, Option<ItemMenu>>>,
    drag: Option<unstyled::RowDrag<K>>,
    #[prop(default = Vec::new())] drops: Vec<unstyled::RowDrops<K>>,
    pastes: Option<Func<K, Vec<String>>>,
    on_paste: Callback<(K, ClipItem)>,
    on_open: Callback<unstyled::CollectionOpen<K>>,
    selected: Option<Memo<Vec<K>>>,
    on_select: Callback<Vec<K>>,
    #[prop(default = create_signal(false))] selecting: Signal<bool>,
    on_edit: Callback<K>,
    on_rename: Callback<(K, String)>,
    on_cancel_edit: Callback<K>,
    #[prop(children)] content: Build<NodeId>,
) -> NodeId
where
    K: Clone + Eq + Hash + 'static,
{
    unstyled::provide_settle(Movement::Settle.spring());
    let several = !on_select.is_empty();
    view! {
        <unstyled::Collection
            api
            label
            item
            current
            highlighted
            editing
            menu={menu.map(|menu| unstyled::ItemMenus::new(
                RenderFn::new(|popup: PopupHandle| view! {
                    <MenuFace popup />
                }),
                menu,
            ))}
            drag
            drops
            pastes
            on_paste={on_paste}
            on_open={on_open}
            selected
            on_select={on_select}
            selecting
            on_edit={on_edit}
            on_rename={on_rename}
            on_cancel_edit={on_cancel_edit}
        >|| {
            if !several {
                return content.call();
            }
            view! {
                <List spacing=Space::None>
                    <ListItem grow=1.0>{content.call()}</ListItem>
                    <unstyled::CollectionSelection>|selection: CollectionSelectionHandle|
                        <SelectionBar selection />
                    </unstyled::CollectionSelection>
                </List>
            }
        }</unstyled::Collection>
    }
}

/// The field an entry's name is edited in, `padding` before the text.
#[component]
fn RenameField(height: Prop<Size>, padding: Space) -> NodeId {
    view! {
        <unstyled::CollectionEntryRename
            geometry={text_area_geometry(TextSize::Base, Padding::horizontal(padding))}
            text={|row: TextRowHandle| view! {
                <FieldText row />
            }}
            face={move |handle: TextInputHandle| view! {
                <FieldFace handle>
                    <Frame
                        height={height}
                        fill=ColorRole::Control
                        border={Border::new(ColorRole::Accent).width(OUTLINE_WIDTH)}
                        radius=Radius::Sm
                    >
                        <List
                            direction=Direction::Horizontal
                            align=Align::Center
                            spacing=Space::None
                        >
                            <ListItem grow=1.0>{handle.field}</ListItem>
                        </List>
                    </Frame>
                </FieldFace>
            }}
        />
    }
}

/// Has the text that the entry of `handle` shows muted while it is disabled, where the text says no
/// colour of its own. Called where its face begins.
fn mute<K>(handle: &CollectionEntryHandle<K>) {
    let item = handle.item;
    let style = create_memo(move || match item.with(|item| item.disabled) {
        true => TextStyle::default().color(TextColor::Muted),
        false => TextStyle::default(),
    });
    provide_text_style(style.into_prop());
}

/// An entry's highlight, which is selected, open, pointed at or pressed, and its outline while what
/// is carried would drop into it.
fn highlight<K>(handle: &CollectionEntryHandle<K>) -> (Memo<ColorRole>, Memo<Option<Border>>) {
    let CollectionEntryHandle {
        item,
        selected,
        current,
        landing,
        hovered,
        active,
        ..
    } = *handle;
    let fill = create_memo(move || {
        let enabled = item.with(|item| !item.disabled);
        match (
            selected.get(),
            enabled && hovered.get(),
            enabled && active.get(),
        ) {
            (_, _, true) => ColorRole::State(StateShade::Pressed),
            (true, true, _) => ColorRole::State(StateShade::PickedHover),
            (true, false, _) => ColorRole::Picked,
            (false, true, _) => ColorRole::State(StateShade::Hover),
            (false, false, _) if current.get() => ColorRole::Control,
            (false, false, _) => ColorRole::None,
        }
    });
    let theme = use_theme();
    let border = create_memo(move || match (landing.get(), current.get()) {
        (true, _) => Some(Border::new(ColorRole::Accent).width(OUTLINE_WIDTH)),
        (false, true) if theme.lined.get() => Some(Border::new(ColorRole::Border)),
        (false, _) => None,
    });
    (fill, border)
}

/// The button for the menu of the entry whose content it is placed in, which has one: a tree's
/// rows place it at their end themselves. Under `MainPointer::Coarse` it is large enough to tap,
/// and in a tree as large as the tree's size has it (`TreeSize`).
#[component]
pub fn CollectionEntryMenuButton() -> NodeId {
    view! {
        <unstyled::CollectionEntryMenuButton>|handle: ButtonHandle|
            <MenuButtonFace handle />
        </unstyled::CollectionEntryMenuButton>
    }
}

#[component]
fn MenuButtonFace(handle: ButtonHandle) -> NodeId {
    let ButtonHandle {
        hovered,
        held,
        focused,
        tooltip,
        ..
    } = handle;
    let fill = create_memo(move || match (held.get(), hovered.get()) {
        (true, _) => ColorRole::State(StateShade::Pressed),
        (false, true) => ColorRole::State(StateShade::Hover),
        (false, false) => ColorRole::None,
    });
    let color = create_memo(move || match hovered.get() || held.get() {
        true => TextColor::Default,
        false => TextColor::Muted,
    });
    let size = use_tree_size();
    let (width, height) = tree::menu_button_room().unwrap_or_else(|| {
        let extent = use_tap_room(Size::Sm);
        (extent, extent)
    });
    let glyph = create_memo(move || match size.get() {
        TreeSize::Compact => TextSize::Xs,
        TreeSize::Comfortable | TreeSize::Large => TextSize::Lg,
    });
    view! {
        <Tooltip label={tooltip}>
            <Frame width={width} height={height} fill={fill} focus={focused} radius=Radius::Sm>
                <Text size={glyph} color={color} align=TextAlign::Center>
                    <Icon glyph=ICON_ELLIPSIS />
                </Text>
            </Frame>
        </Tooltip>
    }
}

/// The test id of a part of the entry `named`, if it is named.
fn part_id(named: Memo<String>, part: &'static str) -> Memo<String> {
    create_memo(move || {
        named.with(|named| match named.is_empty() {
            true => String::new(),
            false => format!("{named}.{part}"),
        })
    })
}
