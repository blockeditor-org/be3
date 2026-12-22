use crate::frame::{Border, ColorRole, Frame, Radius};
use crate::state_shade::StateShade;
use std::hash::Hash;

use crate::button::{Button, ButtonVariant};
use crate::context_menu::MenuFace;
use crate::list::List;
use crate::list::Spacer;
use crate::scroll::{Bleed, Scroll};
use crate::text::{Icon, Text, TextColor, TextSize};
use crate::text_area::{FieldText, text_area_geometry};
use crate::text_input::FieldFace;
use crate::theme::{Density, use_density};
use crate::tokens::{Movement, Padding, Size, Space, Stroke};
use crate::tooltip::Tooltip;
use beui_components_unstyled as unstyled;
use beui_components_unstyled::TextRowHandle;
use beui_components_unstyled::{
    ButtonHandle, Edge, ItemMenu, PopupHandle, PopupTriggerHandle, TextInputHandle, TreeItem,
    TreeRevealHandle, TreeRowEdit, TreeRowHandle, TreeToggleHandle,
};
use beui_view::primitives::{KeepAlive, Kept};
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::Pos2;
use beui_view::types::TextAlign;
use beui_view::types::icons::{
    ICON_ARROW_DOWN, ICON_ARROW_UP, ICON_CHEVRON_DOWN, ICON_CHEVRON_RIGHT, ICON_ELLIPSIS,
};
use beui_view::types::{Align, Direction};

const INDENT: Space = Space::Lg;
const CHEVRON_RADIUS: Radius = Radius::Sm;
const SPACING: Space = Space::Sm;
const PADDING_HORIZONTAL: Space = Space::Xs;
const OUTLINE_WIDTH: Stroke = Stroke::Hairline;
const REVEAL_PADDING: Space = Space::Md;

#[derive(Clone, Copy, PartialEq)]
struct Metrics {
    row: f32,
    indent: f32,
    spacing: f32,
    chevron: f32,
    menu: f32,
    glyph: TextSize,
}

/// The tree's sizes at each density. Density sizes the tree alone: under
/// `Density::Comfortable` its rows are tall enough to tap.
fn metrics(density: Density) -> Metrics {
    match density {
        Density::Compact => Metrics {
            row: Size::Row.px(),
            indent: INDENT.px(),
            spacing: SPACING.px(),
            chevron: Size::Xs.px(),
            menu: Size::Sm.px(),
            glyph: TextSize::Xs,
        },
        Density::Comfortable => Metrics {
            row: Size::TouchRow.px(),
            indent: Space::Xl.px(),
            spacing: Space::Md.px(),
            chevron: Size::Lg.px(),
            menu: Size::Xl.px(),
            glyph: TextSize::Lg,
        },
    }
}

/// What a row's content is built for: its key, and whether the row holds the keyboard focus,
/// for controls in it that take the tab stop only then.
pub struct TreeRow<K> {
    pub key: K,
    pub focused: ReadSignal<bool>,
}

/// The tree face program code uses. Everything left of a row's highlight
/// (indent and chevron) is one button, so a finger there expands the row
/// without opening it. It owns its `Scroll` (`padding` goes inside) and follows
/// `selected`; given `ancestors`, it marks the chevron above a hidden
/// selection and floats a button that reports `on_reveal`, then scrolls the
/// row into view once the caller has expanded its ancestors.
#[component]
pub fn Tree<K>(
    #[prop(default = ComponentRef::new())] api: ComponentRef<unstyled::TreeApi<K>>,
    keys: Prop<Vec<K>>,
    item: Func<K, TreeItem>,
    selected: Prop<Option<K>>,
    ancestors: Option<Func<K, Vec<K>>>,
    #[prop(default = Space::None)] spacing: Prop<Space>,
    #[prop(default = Space::None)] padding: Prop<Space>,
    #[prop(default = Bleed::NONE)] bleed: Bleed,
    row_test_id: Option<Func<K, String>>,
    #[prop(default = String::new())] reveal_test_id: String,
    outline: Option<Func<K, Option<ColorRole>>>,
    menu: Option<Func<K, Option<ItemMenu>>>,
    #[prop(default = None)] editing: Prop<Option<K>>,
    #[prop(default = false)] reorder: bool,
    pastes: Option<Func<K, Vec<String>>>,
    on_paste: Callback<(K, ClipItem)>,
    on_select: Callback<K>,
    on_open: Callback<K>,
    on_expand: Callback<(K, bool)>,
    on_reveal: Callback<K>,
    on_hover_change: Callback<(K, bool)>,
    on_drag_start: Callback<K>,
    on_drag_move: Callback<(K, Pos2)>,
    on_drop: Callback<(K, Pos2)>,
    on_edit: Callback<K>,
    on_rename: Callback<(K, String)>,
    on_cancel_edit: Callback<K>,
    leading: Option<RenderFn<TreeRow<K>, Children<ListItem>>>,
    #[prop(children)] content: Option<RenderFn<TreeRow<K>, NodeId>>,
) -> NodeId
where
    K: Clone + Eq + Hash + 'static,
{
    let content = content.expect("tree requires a `content` builder");
    let row_test_id = row_test_id.unwrap_or_else(|| Func::new(|_| String::new()));
    let outline = outline.unwrap_or_else(|| Func::new(|_| None));
    let viewport = NodeRef::new();
    let ancestors = ancestors.unwrap_or_else(|| Func::new(|_| Vec::new()));
    let pastes = pastes.unwrap_or_else(|| Func::new(|_| Vec::new()));
    let spacing = spacing.get_untracked().px();
    unstyled::provide_settle(Movement::Settle.spring());
    view! {
        <List spacing=Space::None>
            <ListItem grow=1.0>
                <Scroll @node_ref={&viewport} bleed>
                    <Frame padding=padding>
                        <unstyled::Tree
                            api
                            keys
                            item
                            selected
                            ancestors
                            spacing
                            editing
                            reorder
                            pastes
                            on_paste={on_paste}
                            menu={menu.map(|menu| unstyled::ItemMenus::new(
                                RenderFn::new(|popup: PopupHandle| view! {
                                    <MenuFace popup />
                                }),
                                menu,
                            ))}
                            on_select={on_select}
                            on_open={on_open}
                            on_expand={on_expand}
                            on_hover_change={on_hover_change}
                            on_drag_start={on_drag_start}
                            on_drag_move={on_drag_move}
                            on_drop={on_drop}
                            on_edit={on_edit}
                            on_rename={on_rename}
                            on_cancel_edit={on_cancel_edit}
                        >|handle: TreeRowHandle<K>| {
                            let named = row_test_id.call(handle.key.clone());
                            view! {
                                <TreeRowChrome
                                    handle
                                    named
                                    outline={outline}
                                    leading={RowLeading(leading)}
                                    content={content}
                                />
                            }
                        }</unstyled::Tree>
                    </Frame>
                </Scroll>
            </ListItem>
            <unstyled::TreeReveal
                tree={api}
                viewport={viewport}
                on_reveal={on_reveal}
                face={move |handle: TreeRevealHandle| {
                    let named = reveal_test_id.clone();
                    view! {
                        <RevealButton handle named />
                    }
                }}
            />
        </List>
    }
}

#[component]
fn RevealButton(handle: TreeRevealHandle, named: String) -> NodeId {
    let TreeRevealHandle {
        edge,
        label,
        reveal,
    } = handle;
    let glyph = create_memo(move || match edge.get() {
        Edge::Top | Edge::TopStart | Edge::TopEnd => ICON_ARROW_UP,
        Edge::Bottom | Edge::BottomStart | Edge::BottomEnd => ICON_ARROW_DOWN,
    });
    view! {
        <Frame padding=REVEAL_PADDING>
            <Button
                @test_id={named}
                glyph={glyph}
                label={label}
                variant=ButtonVariant::Secondary
                on_click={reveal}
            />
        </Frame>
    }
}

struct RowLeading<K: 'static>(Option<RenderFn<TreeRow<K>, Children<ListItem>>>);

#[component]
fn TreeRowChrome<K>(
    handle: TreeRowHandle<K>,
    named: String,
    outline: Func<K, Option<ColorRole>>,
    leading: RowLeading<K>,
    content: RenderFn<TreeRow<K>, NodeId>,
) -> NodeId
where
    K: Clone + 'static,
{
    let TreeRowHandle {
        key,
        item,
        selected,
        marked,
        focused,
        hovered,
        active,
        toggle,
        target,
        editing,
        edit,
        menu,
        ..
    } = handle;
    let density = use_density();
    let sized = create_memo(move || metrics(density.get()));
    let height = create_memo(move || Size::Custom(sized.get().row));
    let fill = create_memo(move || background(selected.get(), hovered.get(), active.get()));
    let highlight = create_memo({
        let key = key.clone();
        move || outline.call(key.clone())
    });
    let border = create_memo(move || {
        highlight
            .get()
            .map(|color| Border::new(color).width(OUTLINE_WIDTH))
    });
    let row = move || TreeRow {
        key: key.clone(),
        focused,
    };
    let renaming = edit_id(&named);
    let RowLeading(leading) = leading;
    let area = match leading {
        None => content.call(row()),
        Some(leading) => {
            let (glyph, named_content) = (leading.call(row()), content.call(row()));
            view! {
                <List direction=Direction::Horizontal align=Align::Center spacing=SPACING>
                    {glyph}
                    <ListItem grow=1.0>{named_content}</ListItem>
                </List>
            }
        }
    };
    let field = move || {
        let field = view! {
            <RowEditField @test_id={renaming.clone()} edit sized={sized} />
        };
        match leading {
            None => view! {
                <List direction=Direction::Horizontal align=Align::Center spacing=SPACING>
                    <ListItem grow=1.0>{field}</ListItem>
                </List>
            },
            Some(leading) => {
                let glyph = leading.call(row());
                view! {
                    <List direction=Direction::Horizontal align=Align::Center spacing=SPACING>
                        {glyph}
                        <ListItem grow=1.0>{field}</ListItem>
                    </List>
                }
            }
        }
    };
    // A pair of Shows, not one with a kept fallback: the name area is kept, but the editor
    // reads the name once and finishes once, so each rename builds a fresh one.
    let named_field = view! {
        <List align=Align::Stretch spacing=Space::None>
            <KeepAlive>
                <Show value={move || !editing.get()}>
                    <ListItem grow=1.0>
                        <Kept>
                            <unstyled::TreeRowArea target>{area}</unstyled::TreeRowArea>
                        </Kept>
                    </ListItem>
                </Show>
            </KeepAlive>
            <Show value={editing}>{field()}</Show>
        </List>
    };
    let body = match menu {
        None => named_field,
        Some(menu) => {
            let more = more_id(&named);
            view! {
                <List direction=Direction::Horizontal align=Align::Center spacing=SPACING>
                    <ListItem grow=1.0>{named_field}</ListItem>
                    <unstyled::TreeRowMenuButton @test_id={more} menu>|handle: PopupTriggerHandle|
                        <RowMenuFace handle sized={sized} />
                    </unstyled::TreeRowMenuButton>
                </List>
            }
        }
    };
    view! {
        <Frame height={height}>
            <List direction=Direction::Horizontal align=Align::Center spacing=Space::None>
                <Chevron
                    item={item}
                    marked={marked}
                    toggle={toggle}
                    sized={sized}
                    named={chevron_id(&named)}
                />
                <ListItem grow=1.0>
                    <Frame
                        @test_id={row_id(&named)}
                        height={height}
                        fill={fill}
                        border={border}
                        focus={focused}
                        radius=Radius::Md
                        padding={Padding::horizontal(PADDING_HORIZONTAL)}
                    >
                        {body}
                    </Frame>
                </ListItem>
            </List>
        </Frame>
    }
}

#[component]
fn RowEditField(edit: TreeRowEdit, sized: Memo<Metrics>) -> NodeId {
    let height = create_memo(move || Size::Custom(sized.get().row - 2.0 * OUTLINE_WIDTH.px()));
    let padding = Space::Custom(PADDING_HORIZONTAL.px() - OUTLINE_WIDTH.px());
    view! {
        <unstyled::TreeRowEditor
            edit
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

#[component]
fn RowMenuFace(handle: PopupTriggerHandle, sized: Memo<Metrics>) -> NodeId {
    let PopupTriggerHandle {
        open,
        button:
            ButtonHandle {
                hovered,
                active,
                focused,
                tooltip,
                ..
            },
    } = handle;
    let fill = create_memo(move || match (active.get() || open.get(), hovered.get()) {
        (true, _) => ColorRole::State(StateShade::Pressed),
        (false, true) => ColorRole::State(StateShade::Hover),
        (false, false) => ColorRole::None,
    });
    let color = create_memo(move || match hovered.get() || active.get() || open.get() {
        true => TextColor::Default,
        false => TextColor::Muted,
    });
    let extent = create_memo(move || Size::Custom(sized.get().menu));
    let glyph_size = create_memo(move || sized.get().glyph);
    view! {
        <Tooltip label={tooltip}>
            <Frame width={extent} height={extent} fill={fill} focus={focused} radius=CHEVRON_RADIUS>
                <Text size={glyph_size} color={color} align=TextAlign::Center>
                    <Icon glyph=ICON_ELLIPSIS />
                </Text>
            </Frame>
        </Tooltip>
    }
}

#[component]
fn Chevron(
    item: Memo<TreeItem>,
    marked: Memo<bool>,
    toggle: Callback<()>,
    sized: Memo<Metrics>,
    named: String,
) -> NodeId {
    let zone = create_memo(move || {
        let sized = sized.get();
        Size::Custom(item.get().depth as f32 * sized.indent + sized.chevron + sized.spacing)
    });
    view! {
        <Frame width={zone}>
            <List spacing=Space::None>
                <unstyled::TreeToggle
                    item
                    toggle={toggle}
                    button_test_id=named
                >|handle: TreeToggleHandle|
                    <ChevronFace handle item marked={marked} sized={sized} />
                </unstyled::TreeToggle>
            </List>
        </Frame>
    }
}

#[component]
fn ChevronFace(
    handle: TreeToggleHandle,
    item: Memo<TreeItem>,
    marked: Memo<bool>,
    sized: Memo<Metrics>,
) -> NodeId {
    let TreeToggleHandle {
        button:
            ButtonHandle {
                hovered,
                active,
                focused,
                label,
                ..
            },
        expanded,
    } = handle;
    let fill = create_memo(move || match (active.get(), marked.get(), hovered.get()) {
        (true, _, _) => ColorRole::State(StateShade::Pressed),
        (false, true, _) => ColorRole::AccentSoft,
        (false, false, true) => ColorRole::State(StateShade::Hover),
        (false, false, false) => ColorRole::None,
    });
    let color = create_memo(move || match marked.get() || hovered.get() {
        true => TextColor::Default,
        false => TextColor::Muted,
    });
    let glyph = create_memo(move || match expanded.get() {
        true => ICON_CHEVRON_DOWN,
        false => ICON_CHEVRON_RIGHT,
    });
    let indent = create_memo(move || Space::Custom(item.get().depth as f32 * sized.get().indent));
    let width = create_memo(move || Size::Custom(sized.get().chevron));
    let height = create_memo(move || Size::Custom(sized.get().row));
    let glyph_size = create_memo(move || sized.get().glyph);
    view! {
        <Tooltip label={label}>
            <List direction=Direction::Horizontal align=Align::Center spacing=Space::None>
                <Spacer width={indent} />
                <Frame
                    width={width}
                    height={height}
                    fill={fill}
                    border={move || marked.get().then_some(Border::new(ColorRole::Accent).width(OUTLINE_WIDTH))}
                    focus={focused}
                    radius=CHEVRON_RADIUS
                >
                    <Text size={glyph_size} color={color} align=TextAlign::Center>
                        <Icon glyph={glyph} />
                    </Text>
                </Frame>
                <Spacer width=SPACING />
            </List>
        </Tooltip>
    }
}

fn row_id(named: &str) -> String {
    match named.is_empty() {
        true => String::new(),
        false => format!("{named}.row"),
    }
}

fn more_id(named: &str) -> String {
    match named.is_empty() {
        true => String::new(),
        false => format!("{named}.more"),
    }
}

fn edit_id(named: &str) -> String {
    match named.is_empty() {
        true => String::new(),
        false => format!("{named}.rename"),
    }
}

fn chevron_id(named: &str) -> String {
    match named.is_empty() {
        true => String::new(),
        false => format!("{named}.chevron"),
    }
}

fn background(selected: bool, hovered: bool, active: bool) -> ColorRole {
    match (selected, hovered, active) {
        (_, _, true) => ColorRole::State(StateShade::Pressed),
        (true, true, _) => ColorRole::State(StateShade::AccentSoftHover),
        (true, false, _) => ColorRole::AccentSoft,
        (false, true, _) => ColorRole::State(StateShade::Hover),
        (false, false, false) => ColorRole::None,
    }
}
