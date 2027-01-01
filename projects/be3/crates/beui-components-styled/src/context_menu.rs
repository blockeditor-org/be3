use crate::frame::{Border, ColorRole, Frame, Radius};
use crate::place::{AtPlace, Place, Placed};
use beui_view::types::Overflow;
use beui_view::types::Placement;
use beui_view::types::ScrollPosition;
use beui_view::types::icons::Glyph;

use crate::back_slide::BackSlide;
use crate::button::ButtonFace;
use crate::list::{Grid, List};
use crate::material::{PanelFace, row_ink, within_panel};
use crate::row::RowMark;
use crate::row::{RowFace, RowSize, RowTrailing};
use crate::scroll::Scroll;
use crate::search_list::highlight;
use crate::sheet::AnchoredSheet;
use crate::text::{Icon, Text, TextColor, TextSize, Weight, use_icon_size, use_text_room};
use crate::theme::{use_tap_height, use_tap_room};
use crate::tokens::{Length, Padding, Size, Space, Stroke};
use beui_components_unstyled as unstyled;
use beui_components_unstyled::{
    ButtonHandle, MenuItem, MenuMark, MenuPages, MenuRowHandle, MenuRowKind, PopupHandle, SheetWhen,
};
use beui_view::reactive::NodeId;
use beui_view::reactive::OverlayAnchor;
use beui_view::reactive::*;
use beui_view::types::TextAlign;
use beui_view::types::Track;
use beui_view::types::icons::{
    ICON_CHECK, ICON_CHEVRON_DOWN, ICON_CHEVRON_LEFT, ICON_CHEVRON_RIGHT,
};
use beui_view::types::{Align, Align2, Direction, Justify};
use beui_view::types::{Pos2, Vec2};

const PADDING_HORIZONTAL: Space = Space::Lg;
const PADDING_VERTICAL: Space = Space::Sm;
const MENU_PADDING: Space = Space::Sm;
/// How high a row of a menu is where a mouse points at it.
const MENU_ROW: Size = Size::Custom(34.0);
const MENU_RADIUS: Radius = Radius::Card;
const MENU_MAX_WIDTH: f32 = 400.0;
/// Above and below a row that holds more than a line.
const MENU_ROW_ENDS: Space = Space::Xs;
const SHORTCUT_SPACING: Space = Space::Xl2;
const SHEET_PADDING: Space = Space::Md;
/// Above and below the line between two groups of rows.
const SEPARATOR_MARGIN: Space = Space::Xs;
const MENU_ROW_SPACING: Space = Space::Xs2;
const SHEET_CAPTION_PADDING: Space = Space::Lg;
const SHEET_TILE_PADDING: Space = Space::Lg;
const CAPTION_PADDING_VERTICAL: Space = Space::Xs;
const TILE_PADDING: Space = Space::Sm;
const TILE_SPACING: Space = Space::Xs;
const TREE_INDENT: Space = Space::Lg;
const TREE_CHEVRON: Size = Size::Xs;

#[component]
pub fn ContextMenu(
    children: NodeId,
    items: Children<MenuItem>,
    /// Whether what it opens is built (`unstyled::ContextMenu`).
    #[prop(default = create_signal(false))]
    built: Signal<bool>,
    #[prop(default = 0.0)] child_grow: Prop<f32>,
    #[prop(default = false)] disabled: Prop<bool>,
) -> NodeId {
    view! {
        <unstyled::ContextMenu items built disabled={disabled}>||
            <List spacing=Space::None>
                <ListItem grow={child_grow}>{children}</ListItem>
                <unstyled::MenuPopup>|popup: PopupHandle|
                    <MenuFace popup />
                </unstyled::MenuPopup>
            </List>
        </unstyled::ContextMenu>
    }
}

/// A text with a selection, growing by `grow`, with the popup and toolbar of the menu it
/// is placed in: the menu never opens as a sheet, which would cover the text. A
/// field takes all the height it is given to press it by, and a finger's bar is higher than the
/// field (a row's title among its tools), which is in the bar's middle there.
#[component]
pub(crate) fn TextMenuParts(grow: Prop<f32>, children: Child) -> NodeId {
    let justify = Placed::here().look(|place| match place {
        Place::Bar(_) | Place::Slab(_) => Justify::Center,
        _ => Justify::Start,
    });
    view! {
        <List spacing=Space::None justify>
            <ListItem grow>{children}</ListItem>
            <unstyled::MenuPopup sheet=SheetWhen::Never>|popup: PopupHandle|
                <MenuFace popup />
            </unstyled::MenuPopup>
            <SelectionToolbar />
        </List>
    }
}

/// Where a menu of its own opens.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum MenuAnchor {
    /// Over the whole window it is the menu of.
    #[default]
    Window,
    /// Beside a node.
    Node(NodeRef),
    /// At a point of a node, in the node's own units. The menu then moves with the node.
    Point(NodeRef, Vec2),
}

impl IntoProp<MenuAnchor> for &NodeRef {
    fn into_prop(self) -> Prop<MenuAnchor> {
        Prop::Static(MenuAnchor::Node(*self))
    }
}

impl IntoProp<MenuAnchor> for NodeRef {
    fn into_prop(self) -> Prop<MenuAnchor> {
        (&self).into_prop()
    }
}

/// A menu of its own at its `anchor`.
#[component]
pub fn MenuPopup(
    items: Children<MenuItem>,
    #[prop(default = MenuAnchor::Window)] anchor: Prop<MenuAnchor>,
    #[prop(default = false)] open: Binding<bool>,
    #[prop(default = false)] sheet: Prop<bool>,
    overlay: Option<NodeRef>,
) -> NodeId {
    let sheet = create_memo(move || match sheet.get() {
        true => SheetWhen::Always,
        false => SheetWhen::Touched,
    });
    let anchor = anchor.memo();
    let placement = create_memo(move || match anchor.get() {
        MenuAnchor::Window => Placement::Fill,
        MenuAnchor::Node(_) | MenuAnchor::Point(..) => Placement::MENU,
    });
    // Where the point is as the menu opens: the popup then follows the node itself.
    let at = create_memo(move |was: Option<&Option<Pos2>>| {
        if !open.get() {
            return was.copied().flatten();
        }
        let MenuAnchor::Point(node, at) = anchor.get() else {
            return None;
        };
        let node = node.try_get()?;
        // Followed only until the node is laid out.
        let shown = window_rect(node).or_else(|| follow_window_rect(node))?;
        Some(shown.min + at * window_scale(node))
    });
    let anchor = create_memo(move || match anchor.get() {
        MenuAnchor::Window => OverlayAnchor::Point(Pos2::ZERO),
        MenuAnchor::Node(node) | MenuAnchor::Point(node, _) => OverlayAnchor::Node(node),
    });
    view! {
        <unstyled::Menu items open at>||
            <List spacing=Space::None>
                <unstyled::MenuPopup
                    anchor
                    placement={placement}
                    sheet={sheet}
                    overlay
                >|popup: PopupHandle|
                    <MenuFace popup />
                </unstyled::MenuPopup>
            </List>
        </unstyled::Menu>
    }
}

/// The rows of a menu, laid out in place. `on_scroll` hears where its rows scroll, so a host
/// that sizes the menu to them can tell what they need beyond what they were given
/// (`content - viewport`): what they measure is only what their place lets them have.
#[component]
pub fn MenuRows(
    items: Children<MenuItem>,
    #[prop(default = false)] active: Prop<bool>,
    on_scroll: Callback<ScrollPosition>,
) -> NodeId {
    view! {
        <unstyled::Menu items open={Binding::new(active.memo(), Callback::empty())}>||
            <MenuDropdown on_scroll />
        </unstyled::Menu>
    }
}

/// The face of an `unstyled::MenuPopup`: a panel of the menu's rows, or a sheet of them. Public
/// for beui-dock-host, the dock's style; `beui::styled` does not offer it.
#[component]
pub fn MenuFace(popup: PopupHandle) -> NodeId {
    Place::Page.provide();
    match popup.sheet {
        true => view! {
            // The padding is each page's own, so one that slides covers the one beneath from edge to
            // edge.
            <AnchoredSheet popup padding=Space::None>||
                <unstyled::MenuContent
                    slide={|pages: MenuPages| view! {
                        <BackSlide
                            api={pages.api}
                            behind={pages.list}
                            on_back={pages.on_back}
                            on_slide={pages.on_slide}
                        >
                            {pages.page}
                        </BackSlide>
                    }}
                >||
                    <Frame padding=SHEET_PADDING>
                        <List spacing=MENU_ROW_SPACING>
                            <unstyled::MenuBack>|handle: MenuRowHandle|
                                <MenuSheetRow handle />
                            </unstyled::MenuBack>
                            <unstyled::MenuItems>|handle: MenuRowHandle|
                                <MenuSheetRow handle />
                            </unstyled::MenuItems>
                        </List>
                    </Frame>
                </unstyled::MenuContent>
            </AnchoredSheet>
        },
        false => view! {
            <MenuDropdown on_scroll={Callback::empty()} />
        },
    }
}

/// One level of a menu in its panel, whose submenus open beside their rows.
#[component]
fn MenuDropdown(
    on_scroll: Callback<ScrollPosition>,
    /// As the panel it opens from, which a submenu lies beside.
    #[prop(default = within_panel())]
    solid: bool,
    /// The rows of the menus it opened from. Where the window has no room beside those, it lies
    /// over them, and is solid there as any panel over another.
    #[prop(default = Vec::new())]
    beneath: Vec<NodeRef>,
) -> NodeId {
    let rows = NodeRef::new();
    let card = NodeRef::new();
    let mut menus = beneath.clone();
    menus.push(rows);
    let sub = BuildFn::new(move || {
        view! {
            <MenuDropdown on_scroll solid beneath={menus.clone()} />
        }
    });
    let covering = create_signal(solid);
    let built = view! {
        <MenuCard @node_ref=&card on_scroll solid={covering}>
            <unstyled::MenuContent>||
                <List @node_ref=&rows spacing=Space::None>
                    <unstyled::MenuBack>|handle: MenuRowHandle|
                        <MenuRow handle />
                    </unstyled::MenuBack>
                    <unstyled::MenuItems sub={sub.clone()}>|handle: MenuRowHandle|
                        <MenuRow handle />
                    </unstyled::MenuItems>
                </List>
            </unstyled::MenuContent>
        </MenuCard>
    };
    // Once they are built: a `NodeRef` filled later is told to nobody.
    if !solid {
        create_effect(move || covering.set(beneath.iter().any(|rows| covers(card, *rows))));
    }
    built
}

/// Whether the menu in `card` hides something of `rows`, where both are in one window: more than
/// their padding, which a submenu laps beside its row.
fn covers(card: NodeRef, rows: NodeRef) -> bool {
    let (Some(card), Some(rows)) = (card.try_get(), rows.try_get()) else {
        return false;
    };
    if window_of(card) != window_of(rows) {
        return false;
    }
    let shown = follow_window_rect(card).zip(follow_window_rect(rows));
    shown.is_some_and(|(card, rows)| {
        let both = card.intersect(rows);
        both.width() > PADDING_HORIZONTAL.px() && both.height() > 0.0
    })
}

#[component]
fn SelectionToolbar() -> DynamicSegment<ListItem> {
    view! {
        <unstyled::MenuToolbar>||
            <List direction=Direction::Horizontal spacing=Space::None>
                <ListItem max=MENU_MAX_WIDTH shrink=1.0>
                    <PanelFace radius=Radius::Card padding=MENU_PADDING>
                        <List spacing=Space::None>
                            <unstyled::MenuToolbarNotes>|note: MenuRowHandle|
                                <ToolbarNote note />
                            </unstyled::MenuToolbarNotes>
                            <List
                                direction=Direction::Horizontal
                                align=Align::Center
                                spacing=Space::None
                            >
                                <unstyled::MenuToolbarItems>|handle: ButtonHandle|
                                    <ToolbarButton handle />
                                </unstyled::MenuToolbarItems>
                                <unstyled::MenuToolbarMore>|handle: ButtonHandle|
                                    <ToolbarButton handle />
                                </unstyled::MenuToolbarMore>
                            </List>
                        </List>
                    </PanelFace>
                </ListItem>
            </List>
        </unstyled::MenuToolbar>
    }
}

/// What a note says, in a line over the buttons.
#[component]
fn ToolbarNote(note: MenuRowHandle) -> NodeId {
    let detail = note.detail.memo();
    view! {
        <Frame padding={Padding::symmetric(PADDING_HORIZONTAL, PADDING_VERTICAL)}>
            <List direction=Direction::Horizontal align=Align::Center spacing=Space::Lg>
                <ListItem shrink=1.0>
                    <Text size=TextSize::Detail color=TextColor::Muted overflow=Overflow::Ellipsis>
                        {note.label}
                    </Text>
                </ListItem>
                <Show value={move || !detail.with(String::is_empty)}>
                    <Text size=TextSize::Detail color=TextColor::Muted>{detail}</Text>
                </Show>
            </List>
        </Frame>
    }
}

#[component]
fn ToolbarButton(handle: ButtonHandle) -> NodeId {
    view! {
        <AtPlace place=Place::Line>||
            <ButtonFace handle />
        </AtPlace>
    }
}

#[component]
fn MenuRow(handle: MenuRowHandle) -> NodeId {
    match handle.kind {
        MenuRowKind::Caption => view! {
            <MenuCaptionFace handle padding=PADDING_HORIZONTAL />
        },
        MenuRowKind::Grid(columns) => view! {
            <MenuGridFace
                separated={handle.separated}
                columns
                tile_padding=PADDING_VERTICAL
            />
        },
        MenuRowKind::Tile => view! {
            <MenuTileFace handle named=true padding=PADDING_VERTICAL />
        },
        MenuRowKind::Row | MenuRowKind::Note | MenuRowKind::Back => view! {
            <MenuRowFace handle />
        },
    }
}

#[component]
fn MenuRowFace(handle: MenuRowHandle) -> NodeId {
    let MenuRowHandle {
        kind,
        label,
        lead,
        glyph_color,
        detail,
        radio,
        mark,
        end_mark,
        shortcut,
        disabled,
        danger,
        separated,
        has_submenu,
        depth,
        expanded,
        toggle,
        highlighted,
        ..
    } = handle;
    let shortcut = shortcut.memo();
    let disabled = disabled.memo();
    let (danger, color, strength) = row_ink(kind == MenuRowKind::Note, disabled, danger);
    let icon_color = create_memo(move || match (danger.get(), mark.get()) {
        (true, _) => TextColor::Danger,
        (false, MenuMark::Checked) => TextColor::Accent,
        _ => glyph_color
            .get()
            .map_or(TextColor::Muted, TextColor::Custom),
    });
    let has_glyph = create_memo(move || mark.get() != MenuMark::None);
    let mark_width = use_icon_size(TextSize::Body);
    let glyph = create_memo(move || mark_glyph(mark.get()));
    let chosen = create_memo(move || radio && mark.get() == MenuMark::Checked);
    let lead = lead.memo();
    let detail = detail.memo();
    let fill_color = create_memo(move || highlight(highlighted.get()));
    let row = use_tap_room(MENU_ROW);
    let height = create_memo(move || Length::AtLeast(row.get()));
    view! {
        <List spacing=Space::None>
            <Show value={separated}>
                <MenuSeparator />
            </Show>
            <Frame
                fill={fill_color}
                radius=Radius::Row
                height
                align={Align2::new(Align::Stretch, Align::Center)}
                padding={Padding::symmetric(PADDING_HORIZONTAL, MENU_ROW_ENDS)}
            >
                <List
                    direction=Direction::Horizontal
                    align=Align::Center
                    spacing=PADDING_HORIZONTAL
                >
                    <MenuTreeLead depth expanded toggle indent=TREE_INDENT chevron=TREE_CHEVRON />
                    <Show value={move || !lead.with(String::is_empty)}>
                        <Text size=TextSize::Detail color=TextColor::Muted>{lead}</Text>
                    </Show>
                    <Show value={has_glyph}>
                        <Frame width={mark_width} align=Align2::CENTER>
                            <RowMark chosen glyph color={icon_color} strength />
                        </Frame>
                    </Show>
                    <ListItem grow=1.0>
                        <List spacing=Space::Xs2>
                            <Frame opacity={strength}>
                                <Text color align=TextAlign::Start overflow=Overflow::Ellipsis>
                                    {label}
                                </Text>
                            </Frame>
                            <Show value={move || !detail.with(String::is_empty)}>
                                <Text
                                    size=TextSize::Detail
                                    color=TextColor::Muted
                                    align=TextAlign::Start
                                    overflow=Overflow::Ellipsis
                                >
                                    {detail}
                                </Text>
                            </Show>
                        </List>
                    </ListItem>
                    <Show value={move || !shortcut.with(String::is_empty)}>
                        <ListItem gap={SHORTCUT_SPACING.px()}>
                            <Frame opacity={strength}>
                                <Text
                                    size=TextSize::Small
                                    color=TextColor::Muted
                                    align=TextAlign::End
                                >
                                    {shortcut}
                                </Text>
                            </Frame>
                        </ListItem>
                    </Show>
                    <Show value={end_mark}>
                        <Frame width={mark_width} align=Align2::CENTER>
                            <RowMark
                                chosen=radio
                                glyph={Some(ICON_CHECK)}
                                color=TextColor::Accent
                                strength
                            />
                        </Frame>
                    </Show>
                    <Show value={has_submenu}>
                        <Frame opacity={strength}>
                            <Text
                                size=TextSize::Small
                                color=TextColor::Muted
                                align=TextAlign::Center
                            >
                                <Icon glyph=ICON_CHEVRON_RIGHT />
                            </Text>
                        </Frame>
                    </Show>
                </List>
            </Frame>
        </List>
    }
}

/// The glyph of a row's `mark`.
fn mark_glyph(mark: MenuMark) -> Option<Glyph> {
    match mark {
        MenuMark::None | MenuMark::Blank => None,
        MenuMark::Back => Some(ICON_CHEVRON_LEFT),
        MenuMark::Glyph(glyph) => Some(glyph),
        MenuMark::Checked => Some(ICON_CHECK),
    }
}

#[component]
pub(crate) fn MenuTreeLead(
    depth: Prop<Option<usize>>,
    expanded: Prop<Option<bool>>,
    toggle: Callback<()>,
    indent: Space,
    chevron: Size,
) -> DynamicSegment<ListItem> {
    let indent = indent.px();
    let chevron = use_text_room(chevron);
    let expanded = expanded.memo();
    let glyph = create_memo(move || match expanded.get() {
        Some(true) => Some(ICON_CHEVRON_DOWN),
        Some(false) => Some(ICON_CHEVRON_RIGHT),
        None => None,
    });
    let label = create_memo(move || match expanded.get() {
        Some(true) => "Collapse".to_owned(),
        _ => "Expand".to_owned(),
    });
    view! {
        <Show value={depth}>|depth: ReadSignal<usize>|
            <List direction=Direction::Horizontal align=Align::Center spacing=Space::None>
                <Frame width={move || Length::Size(Size::Custom(depth.get() as f32 * indent))} />
                <unstyled::Button
                    label
                    disabled={move || expanded.with(Option::is_none)}
                    tab_stop=false
                    press_focus=false
                    on_click={toggle}
                >|_handle: ButtonHandle|
                    <Frame width=chevron align=Align2::CENTER>
                        <Text size=TextSize::Small color=TextColor::Muted align=TextAlign::Center>
                            <Icon glyph={glyph} />
                        </Text>
                    </Frame>
                </unstyled::Button>
            </List>
        </Show>
    }
}

#[component]
fn MenuCaptionFace(handle: MenuRowHandle, padding: Space) -> NodeId {
    let MenuRowHandle {
        label, separated, ..
    } = handle;
    view! {
        <List spacing=Space::None>
            <Show value={separated}>
                <MenuSeparator />
            </Show>
            <Frame padding={Padding::symmetric(padding, CAPTION_PADDING_VERTICAL)}>
                <Text
                    size=TextSize::Detail
                    weight=Weight::Semibold
                    color=TextColor::Muted
                    align=TextAlign::Start
                    overflow=Overflow::Ellipsis
                >
                    {label}
                </Text>
            </Frame>
        </List>
    }
}

/// The line between two groups of a menu's rows, as far from one as from the other.
#[component]
fn MenuSeparator() -> NodeId {
    view! {
        <Frame padding={Padding::symmetric(MENU_PADDING, SEPARATOR_MARGIN)}>
            <Frame fill=ColorRole::MenuLine height={Size::Custom(Stroke::Hairline.px())} />
        </Frame>
    }
}

/// How many columns a grid may have with room for the names of its tiles.
const NAMED_COLUMNS: usize = 3;

#[component]
fn MenuGridFace(separated: Prop<bool>, columns: usize, tile_padding: Space) -> NodeId {
    view! {
        <List spacing=Space::None>
            <Show value={separated}>
                <MenuSeparator />
            </Show>
            <Grid
                columns={vec![Track::Fraction(1.0); columns]}
                column_spacing=MENU_ROW_SPACING
                row_spacing=MENU_ROW_SPACING
            >
                <unstyled::MenuTiles>|handle: MenuRowHandle|
                    <MenuTileFace handle named={columns <= NAMED_COLUMNS} padding=tile_padding />
                </unstyled::MenuTiles>
            </Grid>
        </List>
    }
}

/// A tile, `padding` above and below what it shows.
#[component]
fn MenuTileFace(
    handle: MenuRowHandle,
    /// Whether its label is under its icon, which alone has room in a grid of many columns.
    named: bool,
    padding: Space,
) -> NodeId {
    let MenuRowHandle {
        label,
        glyph,
        glyph_color,
        checked,
        disabled,
        highlighted,
        ..
    } = handle;
    let disabled = disabled.memo();
    let ticked = create_memo(move || checked.get() == Some(true));
    let (_, plain, strength) = row_ink(false, disabled, Prop::Static(false));
    let own = move |color: TextColor| match ticked.get() {
        true => TextColor::Accent,
        false => color,
    };
    let color = create_memo(move || own(plain.get()));
    let icon_color =
        create_memo(move || own(glyph_color.get().map_or(plain.get(), TextColor::Custom)));
    let fill_color = create_memo(move || highlight(highlighted.get()));
    let border = create_memo(move || ticked.get().then_some(Border::new(ColorRole::Accent)));
    view! {
        <Frame
            fill={fill_color}
            border
            radius=Radius::Row
            height={use_tap_height()}
            align={Align2::new(Align::Stretch, Align::Center)}
            padding={Padding::symmetric(TILE_PADDING, padding)}
        >
            <Frame opacity={strength}>
                <List align=Align::Center spacing=TILE_SPACING>
                    <Text size=TextSize::Title align=TextAlign::Center>
                        <Icon glyph={glyph} color={icon_color} />
                    </Text>
                    {named.then(|| view! {
                        <Text
                            size=TextSize::Small
                            color
                            align=TextAlign::Center
                            overflow=Overflow::Ellipsis
                        >
                            {label}
                        </Text>
                    })}
                </List>
            </Frame>
        </Frame>
    }
}

#[component]
fn MenuSheetRow(handle: MenuRowHandle) -> NodeId {
    match handle.kind {
        MenuRowKind::Caption => view! {
            <MenuCaptionFace handle padding=SHEET_CAPTION_PADDING />
        },
        MenuRowKind::Grid(columns) => view! {
            <MenuGridFace
                separated={handle.separated}
                columns
                tile_padding=SHEET_TILE_PADDING
            />
        },
        MenuRowKind::Tile => view! {
            <MenuTileFace handle named=true padding=SHEET_TILE_PADDING />
        },
        MenuRowKind::Row | MenuRowKind::Note | MenuRowKind::Back => view! {
            <MenuSheetRowFace handle />
        },
    }
}

#[component]
fn MenuSheetRowFace(handle: MenuRowHandle) -> NodeId {
    let MenuRowHandle {
        label,
        lead,
        glyph_color,
        detail,
        radio,
        mark,
        end_mark,
        kind,
        disabled,
        danger,
        separated,
        has_submenu,
        depth,
        expanded,
        toggle,
        highlighted,
        active,
        ..
    } = handle;
    let leading = create_memo(move || mark.get() != MenuMark::None);
    let glyph_color = create_memo(move || match mark.get() {
        MenuMark::Checked => Some(TextColor::Accent),
        _ => glyph_color.get().map(TextColor::Custom),
    });
    let glyph = create_memo(move || mark_glyph(mark.get()));
    let chosen = create_memo(move || radio && mark.get() == MenuMark::Checked);
    let trailing = create_memo(move || match (has_submenu.get(), end_mark.get()) {
        (true, _) => RowTrailing::Chevron,
        (false, true) if radio => RowTrailing::Chosen,
        (false, true) => RowTrailing::Check,
        (false, false) => RowTrailing::None,
    });
    view! {
        <List spacing=Space::None>
            <Show value={separated}>
                <MenuSeparator />
            </Show>
            <RowFace
                hovered=highlighted
                active
                disabled
                danger
                note={kind == MenuRowKind::Note}
                size=RowSize::Touch
                label
                lead
                chosen
                glyph
                glyph_color
                detail
                leading
                trailing={trailing}
                depth
                expanded
                toggle
            />
        </List>
    }
}

#[component]
fn MenuCard(
    on_scroll: Callback<ScrollPosition>,
    solid: Prop<bool>,
    #[prop(children)] content: Build<NodeId>,
) -> NodeId {
    view! {
        <List direction=Direction::Horizontal spacing=Space::None>
            <ListItem min={Size::Menu.px()} max=MENU_MAX_WIDTH shrink=1.0>
                <PanelFace radius=MENU_RADIUS solid>
                    <List spacing=Space::None>
                        <ListItem shrink=1.0>
                            <Scroll fit=true on_change={on_scroll}>
                                <Frame padding=MENU_PADDING>{content.call()}</Frame>
                            </Scroll>
                        </ListItem>
                    </List>
                </PanelFace>
            </ListItem>
        </List>
    }
}
