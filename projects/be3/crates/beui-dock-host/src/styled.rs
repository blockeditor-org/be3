use beui_components_styled::Material;
use beui_components_styled::material::{BEAK, Pane};
use beui_components_styled::place::{AtPlace, Place, WINDOW_RADIUS};
use beui_components_unstyled::{Action, Beside, MenuNode, NameEnd};
use beui_view::types::AboveEmbeds;
use beui_view::types::Overflow;
use beui_view::types::icons::Glyph;
mod stack;
mod switch;

use beui_components_styled::frame::{Border, ColorRole, Frame, Radius};

use crate::unstyled as dock;
pub use crate::unstyled::{
    DockApi, DockArea, DockDisplay, DockHostLayout, DockTabKeys, DockWindowActions, HANDLE_REACH,
    HiddenBand,
};
use crate::unstyled::{
    DockAwayHandle, DockBackHandle, DockBarBandHandle, DockBarHandle, DockBesideHandle,
    DockChromeHandle, DockCoverHandle, DockCurves, DockDialogHandle, DockDialogSheetHandle,
    DockGripHandle, DockPathHandle, DockPlateHandle, DockPlateShape, DockPreviewHandle,
    DockSplitterHandle, DockStackHandle, DockStripHandle, DockSwitchHandle, DockSwitcherHandle,
    DockTabHandle,
};
use beui_components_styled::NameField;
use beui_components_styled::PageEdge;
use beui_components_styled::Picture;
use beui_components_styled::backdrop::Backdrop;
use beui_components_styled::button::{Button, title_row};
use beui_components_styled::context_menu::MenuFace;
use beui_components_styled::count_badge::CountBadge;
use beui_components_styled::pressable::Pressable;
use beui_components_styled::sheet::ModalSheet;
use beui_components_styled::text::{
    Icon, Text, TextColor, TextSize, provide_on_glass, use_text_room,
};
use beui_components_styled::theme::{
    BESIDE_WIDTH, NARROW_WIDTH, PHONE_LANDSCAPE_WIDTH, SHORT_HEIGHT, use_theme,
};
use beui_components_styled::tokens::{CornerSet, Movement, Padding, Size, Space, Stroke};
use beui_components_styled::toolbar::{Toolbar, ToolbarRoom};
use beui_components_styled::tooltip::Tooltip;
use beui_components_styled::{Length, List, MenuNodes, Scroll, Separator};
use beui_components_unstyled as unstyled;
use beui_components_unstyled::Container;
use beui_components_unstyled::PopupHandle;
use beui_dock::styled::{BAND_FILL, PLATE_EDGE};
use beui_dock::{DockEdge, DockHostLink, DockMode, DockPathPlace, Entry};
use beui_view::component_ref::ComponentRef;
use beui_view::measure::measure;
use beui_view::primitives::Interactive;
use beui_view::types::Align2;
use beui_view::types::MainPointer;
use beui_view::types::PointerPress;
use beui_view::types::ScrollPosition;
use beui_view::types::pixel_grid::PixelGrid;
use beui_view::types::{Align, Direction, Sides, Vec2};
use std::rc::Rc;

use beui_view::primitives::{Layers, Spacer};
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::Image;
use beui_view::types::Modifiers;
use beui_view::types::TextAlign;
use beui_view::types::icons::{
    ICON_ARROW_LEFT, ICON_CHEVRON_DOWN, ICON_ELLIPSIS, ICON_GRIP_VERTICAL, ICON_LOCK,
    ICON_MAXIMIZE, ICON_MINIMIZE, ICON_PANEL_LEFT, ICON_X,
};
use stack::{DockCover, DockStackBar, DockSwitcher};
use switch::DockSwitchPanel;

const TAB_PADDING_HORIZONTAL: Space = Space::Md;
/// How far apart the pieces of a row are.
const GAP: Space = Space::Custom(Stroke::Hairline.px());
/// How far past the dock's own edge a plate goes on, so that its rounded edge is out of sight.
const PLATE_REACH: f32 = 16.0;
/// The rounding of a page in a corner of its window, within the edge its plate leaves around it.
const PAGE_RADIUS: Radius = Radius::Card;
/// How far a shown tab reaches into its body's plate, to be one with it.
const TAB_REACH: f32 = 8.0;
const SHOWN_TAB_RADIUS: Radius = Radius::Row;
/// How far from the sides and the top of its tab the line of the focused pane is.
const LINE_ENDS: Space = Space::Sm;
const LINE_INSET: Space = Space::Xs2;
const ACCENT_LINE: Size = Size::Custom(Stroke::Focus.px());
const TAB_SPACING: Space = Space::Md;
const ROOMY_BAR: f32 = 400.0;
/// The width a name is edited in.
const NAME_ROOM: Size = Size::Custom(160.0);
/// How high it is.
const NAME_HEIGHT: Size = Size::Md;
/// How many of the places above a page its tab names, each with at least so much room.
const PLACES_NAMED: usize = 2;
const PLACE_ROOM: Size = Size::Custom(64.0);
/// The room of the menu of the others.
const PLACES_MENU: Size = Size::Custom(48.0);
/// Narrower than this a pane's bar has one of its page's tools beside the button for the rest.
const NAMED_BAR: f32 = 300.0;
const BAR_PADDING: Space = Space::Xs;
const BAR_MARGIN: Space = Space::Md;
const GRIP_WIDTH: Size = Size::Md;
const WINDOW_OUTLINE: Stroke = Stroke::Focus;
/// The seam between two panes, where what is behind the window shows.
const SPLITTER_LINE: f32 = 3.0;
const SPLITTER_REACH: f32 = 3.0;
/// Where lines alone tell panes apart a seam is a line with paper on either side, over what the
/// panes lie on. Its padding, rounded up to whole pixels, is to leave none of that beside the paper
/// at any scale, so it is a little less than what the seam is held from.
const PAPER_SPILL: f32 = 0.75;
const GROUP_GLYPH: Size = Size::Xs;
const AWAY_SPACING: Space = Space::Lg;
const AWAY_PADDING: Space = Space::Xl3;
const PREVIEW_OPACITY: f32 = 0.92;
const WAITING_DOT: Size = Size::Custom(6.0);

const CURVES: DockCurves = DockCurves {
    ease: Movement::Settle.easing(),
    pull: Movement::Pull.spring(),
};

/// How much larger a floating window of one pane is than the page it shows: its title bar and what
/// its plate leaves around the page.
pub fn use_window_chrome() -> Memo<Vec2> {
    let row = title_row();
    create_memo(move || Vec2::new(0.0, row.get().px()) + Vec2::splat(2.0 * PLATE_EDGE.px()))
}

/// How high a piece of a title bar is. Where lines alone tell pieces apart the row ends in one, but
/// under the shown tab, which is one with its page.
fn piece_height(shown: impl Fn() -> bool + 'static) -> Memo<Size> {
    let row = title_row();
    let lined = use_theme().lined;
    create_memo(move || {
        let row = row.get();
        match lined.get() && !shown() {
            true => Size::Custom(row.px() - Stroke::Hairline.px()),
            false => row,
        }
    })
}

#[component]
pub fn DockHost(
    #[prop(default = DockHostLayout::new())] layout: DockHostLayout,
    #[prop(default = ComponentRef::new())] api: ComponentRef<DockApi>,
    bars: Option<Rc<dyn DockHostLink>>,
    #[prop(default = None)] drag_modifier: Prop<Option<Modifiers>>,
    #[prop(default = DockTabKeys::CTRL)] tab_keys: Prop<DockTabKeys>,
    #[prop(children)] content: Build<NodeId>,
) -> NodeId {
    let mode = layout.mode();
    let row = title_row();
    let theme = use_theme();
    let back_shade = create_memo(move || ColorRole::ScrimSoft.resolve(&theme));
    let fill = create_memo(move || match mode.get() {
        DockMode::Stacked => ColorRole::Background,
        DockMode::Tiled | DockMode::Compact => ColorRole::None,
    });
    beui_components_unstyled::provide_settle(Movement::Settle.spring());
    view! {
        <dock::DockHost
            layout
            api
            bars
            stack_below=NARROW_WIDTH
            beside_from=BESIDE_WIDTH
            short_below=SHORT_HEIGHT
            short_narrower_than=PHONE_LANDSCAPE_WIDTH
            drag_modifier
            tab_keys
            splitter_thickness=SPLITTER_LINE
            splitter_reach=SPLITTER_REACH
            icon_sidebar_width={create_memo(move || row.get().px())}
            tab_spacing={GAP.px()}
            window_border={WINDOW_OUTLINE.px()}
            back_shade={back_shade}
            page_edge={|beside: Beside| view! {
                <PageEdge beside />
            }}
            menu={|popup: PopupHandle| view! {
                <MenuFace popup />
            }}
            content={move || content.call()}
            frame={move |body: NodeId| view! {
                <Frame fill={fill} fill_insets=true>{body}</Frame>
            }}
            over={move |body: NodeId| view! {
                <DockOverFace>{body}</DockOverFace>
            }}
            fullscreen={move |body: NodeId| view! {
                <Frame fill=ColorRole::Background>{body}</Frame>
            }}
            away={move |handle: DockAwayHandle| view! {
                <DockAwayFace handle />
            }}
            loading={move |handle: DockCoverHandle| view! {
                <DockCover handle />
            }}
            stack={move |handle: DockStackHandle| view! {
                <DockStackBar handle />
            }}
            switcher={move |handle: DockSwitcherHandle| view! {
                <DockSwitcher handle />
            }}
            switch={move |handle: DockSwitchHandle| view! {
                <DockSwitchPanel handle />
            }}
            dialog_chrome={move |handle: DockDialogHandle| view! {
                <DockDialogFace handle />
            }}
            dialog_sheet={move |handle: DockDialogSheetHandle| view! {
                <DockDialogSheetFace handle />
            }}
            curves=CURVES
            plate={move |handle: DockPlateHandle| view! {
                <DockPlateFace handle />
            }}
            tab={move |handle: DockTabHandle| view! {
                <DockTabFace handle />
            }}
            chrome={move |handle: DockChromeHandle| view! {
                <DockChromeFace handle />
            }}
            bar={move |handle: DockBarHandle| view! {
                <DockBarFace handle />
            }}
            splitter={move |handle: DockSplitterHandle| view! {
                <DockSplitterFace handle />
            }}
            strip={move |handle: DockStripHandle| view! {
                <DockStrip handle />
            }}
            grip={move |handle: DockGripHandle| view! {
                <DockGrip handle />
            }}
            bar_margin={BAR_MARGIN.px()}
            bar_band={move |handle: DockBarBandHandle| view! {
                <DockBarBandFace handle />
            }}
            preview={move |handle: DockPreviewHandle| match handle {
                DockPreviewHandle::Floating { title, icons } => view! {
                    <DockDragPreview title icons />
                },
                DockPreviewHandle::Opening { content, shape } => view! {
                    <DockOpening content shape />
                },
                DockPreviewHandle::Unopened { title, icons } => view! {
                    <DockUnopened title icons />
                },
            }}
        />
    }
}

#[component]
fn DockAwayFace(handle: DockAwayHandle) -> NodeId {
    let DockAwayHandle { title, leave, .. } = handle;
    let message = create_memo(move || format!("{} is full screen", title.get()));
    view! {
        <Frame
            fill=ColorRole::Background
            fill_insets=true
            align=Align::Center
            padding=AWAY_PADDING
            @test_id="dock.away"
        >
            <List align=Align::Center spacing=AWAY_SPACING>
                <Text size=TextSize::Page color=TextColor::Muted align=TextAlign::Center>
                    <Icon glyph=ICON_MAXIMIZE />
                </Text>
                <Text align=TextAlign::Center>{message}</Text>
                <Button
                    label="Leave full screen"
                    glyph=ICON_MINIMIZE
                    @test_id="dock.away.leave"
                    on_click={move || leave.call(())}
                />
            </List>
        </Frame>
    }
}

#[component]
fn DockTabFace(handle: DockTabHandle) -> NodeId {
    provide_on_glass(|| true);
    let DockTabHandle {
        entry,
        title,
        icons,
        picture,
        unread,
        path,
        selected,
        pane_focused,
        hovered,
        active,
        focused,
        takes,
        dragged,
        closable,
        waiting,
        notice,
        close,
        close_label,
        vertical,
        icons_only,
        test_key,
        naming,
        on_named,
        ..
    } = handle;
    let noticed = create_memo(move || notice.with(Option::is_some));
    let title = create_memo(move || notice.get().unwrap_or_else(|| title.get()));
    let waiting_test_id =
        create_memo(move || test_key.with(|key| waiting_test_id(entry, key.as_deref())));
    let close_test_id = create_memo(move || test_key.with(|key| close_test_id(key.as_deref())));
    view! {
        <List spacing=Space::None>
            <Show
                value={icons_only}
                fallback={move || view! {
                    <DockTabChrome
                        title
                        icons
                        picture
                        unread
                        path
                        vertical
                        selected
                        pane_focused
                        hovered
                        active
                        focused
                        takes
                        dragged
                        closable
                        waiting
                        noticed
                        waiting_test_id
                        close_test_id
                        close={close}
                        close_label
                        naming
                        on_named
                    />
                }}
            >
                <DockIconTab
                    title
                    icons
                    picture
                    vertical
                    selected
                    pane_focused
                    hovered
                    active
                    focused
                    takes
                    dragged
                    waiting
                    noticed
                />
            </Show>
        </List>
    }
}

/// A tab's piece of its row: one with its body's plate while it is `selected`, with a line of the
/// accent colour along its top (or its side, in a sidebar) while its pane is the focused one.
#[component]
fn TabPiece(
    vertical: bool,
    selected: Memo<bool>,
    pane_focused: Memo<bool>,
    hovered: ReadSignal<bool>,
    active: ReadSignal<bool>,
    focused: ReadSignal<bool>,
    takes: Memo<bool>,
    dragged: Memo<bool>,
    noticed: Memo<bool>,
    children: NodeId,
) -> NodeId {
    let height = match vertical {
        true => title_row(),
        false => piece_height(move || selected.get()),
    };
    let material = create_memo(
        move || match (dragged.get() || noticed.get(), selected.get()) {
            (true, _) => Material::Marked,
            (false, true) => Material::Plate,
            (false, false) => Material::Chrome,
        },
    );
    let shown = create_memo(move || material.get() == Material::Plate);
    let behind = create_memo(move || match shown.get() {
        true => Material::Behind,
        false => Material::None,
    });
    let corners = create_memo(move || match (shown.get(), vertical) {
        (false, _) => CornerSet::NONE,
        (true, false) => CornerSet::TOP,
        (true, true) => CornerSet::LEFT,
    });
    let line = create_memo(move || match shown.get() && pane_focused.get() {
        true => ColorRole::Accent,
        false => ColorRole::None,
    });
    let reach = create_memo(move || match (shown.get(), vertical) {
        (false, _) => Sides::ZERO,
        (true, false) => Sides::ZERO.bottom(TAB_REACH),
        (true, true) => Sides::ZERO.right(TAB_REACH),
    });
    let (line_width, line_height) = match vertical {
        false => (Length::INTRINSIC, Length::Size(ACCENT_LINE)),
        true => (Length::Size(ACCENT_LINE), Length::INTRINSIC),
    };
    let line_align = match vertical {
        false => Align2::new(Align::Stretch, Align::Start),
        true => Align2::new(Align::Start, Align::Stretch),
    };
    // Within the light along the tab's edge, and clear of its round corners.
    let line_padding = match vertical {
        false => Padding::new(LINE_ENDS, LINE_INSET, LINE_ENDS, Space::None),
        true => Padding::new(LINE_INSET, LINE_ENDS, Space::None, LINE_ENDS),
    };
    view! {
        <Pane material={behind} height>
            <Pane
                material
                hovered={move || hovered.get() || active.get()}
                focus={focused}
                radius=SHOWN_TAB_RADIUS
                corners
                reach
            >
                <Layers>
                    {children}
                    <Frame padding=line_padding align=line_align>
                        <Frame
                            width=line_width
                            height=line_height
                            fill={line}
                            radius=Radius::Full
                        />
                    </Frame>
                    <Frame border={taking(takes)} radius=SHOWN_TAB_RADIUS corners inert=true />
                </Layers>
            </Pane>
        </Pane>
    }
}

/// Says that what a tab holds lies on a plate while it is shown (`TabPiece`), which has the colours
/// of the page it is of, and else on glass.
fn provide_shown_on_plate(selected: Memo<bool>, dragged: Memo<bool>, noticed: Memo<bool>) {
    provide_on_glass(move || !selected.get() || dragged.get() || noticed.get());
}

/// The border of a tab that what is carried would go into.
fn taking(takes: Memo<bool>) -> Memo<Option<Border>> {
    create_memo(move || takes.get().then_some(Border::FOCUS))
}

#[component]
fn DockIconTab(
    title: Memo<String>,
    icons: Memo<Vec<Glyph>>,
    picture: Memo<Option<Image>>,
    vertical: bool,
    selected: Memo<bool>,
    pane_focused: Memo<bool>,
    hovered: ReadSignal<bool>,
    active: ReadSignal<bool>,
    focused: ReadSignal<bool>,
    takes: Memo<bool>,
    dragged: Memo<bool>,
    waiting: Memo<bool>,
    noticed: Memo<bool>,
) -> NodeId {
    provide_shown_on_plate(selected, dragged, noticed);
    let label = create_memo(
        move || match (waiting.get() || noticed.get(), selected.get()) {
            (true, _) => TextColor::Accent,
            (false, true) if pane_focused.get() => TextColor::Accent,
            (false, true) => TextColor::Default,
            (false, false) => TextColor::Muted,
        },
    );
    let row = title_row();
    let width = create_memo(move || Length::AtLeast(row.get()));
    let glyph = create_memo(move || icons.with(|icons| icons.first().copied()));
    let initial = create_memo(move || {
        title
            .with(|title| {
                title
                    .chars()
                    .next()
                    .map(char::to_uppercase)
                    .map(String::from_iter)
            })
            .unwrap_or_default()
    });
    view! {
        <Tooltip label={title}>
            <TabPiece vertical selected pane_focused hovered active focused takes dragged noticed>
                <Frame width={width} align=Align::Center>
                    <List align=Align::Center spacing=Space::None>
                        <Show
                            value={move || picture.with(Option::is_some)}
                            fallback={move || view! {
                                <Show
                                    value={move || glyph.with(Option::is_some)}
                                    fallback={move || view! {
                                        <Text color={label} align=TextAlign::Center>{initial}</Text>
                                    }}
                                >
                                    <Text color={label} align=TextAlign::Center>
                                        <Icon glyph={glyph} />
                                    </Text>
                                </Show>
                            }}
                        >
                            <TabPicture picture={picture} />
                        </Show>
                    </List>
                </Frame>
            </TabPiece>
        </Tooltip>
    }
}

/// The icons of a tab's documents, side by side.
#[component]
fn TabIcons(
    icons: Memo<Vec<Glyph>>,
    color: Prop<TextColor>,
    #[prop(default = TextSize::Body)] size: TextSize,
) -> NodeId {
    let placed = create_memo(move || icons.get().into_iter().enumerate().collect::<Vec<_>>());
    view! {
        <List direction=Direction::Horizontal align=Align::Center spacing=Space::Xs2>
            <ForEach value={placed}>|(_, glyph): (usize, Glyph)|
                <Text color={color.clone()} size={size} align=TextAlign::Center>
                    <Icon glyph />
                </Text>
            </ForEach>
        </List>
    }
}

#[component]
fn DockTabChrome(
    title: Memo<String>,
    icons: Memo<Vec<Glyph>>,
    picture: Memo<Option<Image>>,
    unread: Memo<u32>,
    path: Option<DockPathHandle>,
    vertical: bool,
    selected: Memo<bool>,
    pane_focused: Memo<bool>,
    hovered: ReadSignal<bool>,
    active: ReadSignal<bool>,
    focused: ReadSignal<bool>,
    takes: Memo<bool>,
    dragged: Memo<bool>,
    closable: Memo<bool>,
    waiting: Memo<bool>,
    noticed: Memo<bool>,
    waiting_test_id: Memo<String>,
    close_test_id: Memo<String>,
    close: Callback<()>,
    close_label: &'static str,
    naming: Memo<bool>,
    on_named: Callback<NameEnd>,
) -> NodeId {
    provide_shown_on_plate(selected, dragged, noticed);
    let label = create_memo(move || match (noticed.get(), selected.get()) {
        (true, _) => TextColor::Accent,
        (false, true) => TextColor::Default,
        (false, false) => TextColor::Muted,
    });
    let shows_picture = create_memo(move || picture.with(Option::is_some));
    let laid = NodeRef::new();
    // Of the places above its page, which are read only where they fit.
    let above = path.map(|path| {
        let (room, name, menu) = (
            places_room(path, laid),
            use_text_room(PLACE_ROOM),
            use_text_room(PLACES_MENU),
        );
        let shown = create_memo(move || {
            let (name, menu) = (name.get().px(), menu.get().px());
            if !selected.get() || room.get() < name.min(menu) {
                return None;
            }
            places_named(path.places.call(()).len(), room.get(), name, menu)
        });
        (path, room, shown)
    });
    let (name_room, name_height) = (use_text_room(NAME_ROOM), use_text_room(NAME_HEIGHT));
    let title_grow = if vertical { 1.0 } else { 0.0 };
    // The places give way before it does.
    let title_shrink = move || match above {
        _ if vertical => 0.0,
        Some((.., shown)) if shown.get().is_some() => 0.0,
        _ => 1.0,
    };
    let sign = create_memo(move || match selected.get() && pane_focused.get() {
        true => TextColor::Accent,
        false => label.get(),
    });
    view! {
        <TabPiece vertical selected pane_focused hovered active focused takes dragged noticed>
            <Frame padding={Padding::horizontal(TAB_PADDING_HORIZONTAL)}>
                <List direction=Direction::Horizontal align=Align::Center spacing=TAB_SPACING>
                    <Show value={move || !shows_picture.get() && !icons.with(Vec::is_empty)}>
                        <TabIcons icons color={sign} />
                    </Show>
                    <Show value={shows_picture}>
                        <TabPicture picture={picture} />
                    </Show>
                    <ListItem grow=title_grow shrink={1.0 - title_grow}>
                        <List
                            direction=Direction::Horizontal
                            align=Align::Center
                            spacing=Space::None
                        >
                            {above.map(|(path, room, shown)| view! {
                                <Dynamic value={shown} fallback=()>|named: usize|
                                    <ListItem @node_ref=&laid shrink=1.0 max={room}>
                                        <DockPlaces path named />
                                    </ListItem>
                                </Dynamic>
                            })}
                            <ListItem grow=title_grow shrink={title_shrink}>
                                <Show
                                    value={naming}
                                    fallback={move || view! {
                                        <Text color={label} overflow=Overflow::Ellipsis>
                                            {title}
                                        </Text>
                                    }}
                                >
                                    <Frame width={name_room} height={name_height}>
                                        <NameField
                                            @test_id="dock.tab.name"
                                            name={title.get_untracked()}
                                            height={name_height}
                                            padding=Space::Xs2
                                            on_end={on_named}
                                        />
                                    </Frame>
                                </Show>
                            </ListItem>
                        </List>
                    </ListItem>
                    <Show value={move || unread.get() > 0}>
                        <Tooltip label={move || format!("{} unread", unread.get())}>
                            <CountBadge count={unread} />
                        </Tooltip>
                    </Show>
                    <Show value={waiting}>
                        <Frame
                            @test_id={waiting_test_id}
                            width=WAITING_DOT
                            height=WAITING_DOT
                            radius=Radius::Full
                            fill=ColorRole::Accent
                        />
                    </Show>
                    <Show value={closable}>
                        <CloseButton
                            named={close_test_id}
                            label={close_label}
                            place=Place::Row
                            on_click={close}
                        />
                    </Show>
                </List>
            </Frame>
        </TabPiece>
    }
}

#[component]
fn TabPicture(picture: Memo<Option<Image>>) -> NodeId {
    view! {
        <Frame width=GROUP_GLYPH height=GROUP_GLYPH>
            <Picture image={picture} />
        </Frame>
    }
}

#[component]
fn DockChromeFace(handle: DockChromeHandle) -> NodeId {
    let DockChromeHandle {
        window,
        inside,
        see_through,
        content,
    } = handle;
    // What is around it fills the seams within it too.
    let material = create_memo(move || match see_through.get() || inside.get() {
        true => Material::None,
        false => Material::Seam,
    });
    // The edge of its glass parts a window from what is beneath it, and this does where it has none.
    let border = window.then(|| Border::EDGE.offset(Stroke::Hairline));
    let radius = match window {
        true => WINDOW_RADIUS,
        false => Radius::None,
    };
    view! {
        <Pane material radius corners=CornerSet::ALL border={border} fill_insets=true>
            {content}
        </Pane>
    }
}

/// The corners of its floating window that what has `shape` is at.
fn shape_corners(shape: Memo<DockPlateShape>) -> Memo<CornerSet> {
    create_memo(move || {
        let DockPlateShape { floating, edges } = shape.get();
        let corner = |one: bool, other: bool| floating && one && other;
        CornerSet::new(
            corner(edges.top, edges.left),
            corner(edges.top, edges.right),
            corner(edges.bottom, edges.right),
            corner(edges.bottom, edges.left),
        )
    })
}

/// What a pane's content lies on, a little inside its edges.
#[component]
fn DockPlateFace(handle: DockPlateHandle) -> NodeId {
    let DockPlateHandle {
        see_through,
        shape,
        body,
    } = handle;
    let corners = shape_corners(shape);
    let padding = create_memo(move || {
        let DockPlateShape { floating, edges } = shape.get();
        let inset = |along: bool| match see_through.get() || (along && !floating) {
            true => Space::None,
            false => PLATE_EDGE,
        };
        Padding::new(
            inset(edges.left),
            inset(edges.top),
            inset(edges.right),
            inset(edges.bottom),
        )
    });
    let reach = create_memo(move || {
        let DockPlateShape { floating, edges } = shape.get();
        let past = |along: bool| match along && !floating {
            true => PLATE_REACH,
            false => 0.0,
        };
        Sides::new(
            past(edges.left),
            past(edges.top),
            past(edges.right),
            past(edges.bottom),
        )
    });
    view! {
        <Pane
            material={move || match see_through.get() {
                true => Material::None,
                false => Material::Plate,
            }}
            radius=WINDOW_RADIUS
            corners
            padding
            reach
            fill_insets=true
        >
            <Frame
                fill_insets=true
                radius={move || match see_through.get() {
                    true => WINDOW_RADIUS,
                    false => PAGE_RADIUS,
                }}
                corners
                clip={move || corners.get() != CornerSet::NONE}
            >
                {body}
            </Frame>
        </Pane>
    }
}

fn dialog_outline(focused: Memo<bool>, attention: Memo<bool>) -> Memo<Option<Border>> {
    create_memo(move || {
        let color = match (attention.get(), focused.get()) {
            (true, _) => ColorRole::Danger,
            (false, true) => ColorRole::Accent,
            (false, false) => ColorRole::Edge,
        };
        Some(Border::new(color).width(WINDOW_OUTLINE))
    })
}

/// A dialog on a phone: a sheet titled as its window would be, at its body's height, up to
/// `Detent::High` for a large form, which can be lowered to the stops below.
#[component]
fn DockDialogSheetFace(handle: DockDialogSheetHandle) -> NodeId {
    let DockDialogSheetHandle {
        tab,
        title,
        open,
        close,
        outside,
        body,
    } = handle;
    view! {
        <ModalSheet open on_dismiss={close} on_outside={outside}>||
            <List spacing=Space::Md @test_id={format!("dock.dialog.{}.sheet", tab.value())}>
                <Frame padding={Padding::horizontal(Space::Xl)}>
                    <Text size=TextSize::Name>{title}</Text>
                </Frame>
                {body.call()}
            </List>
        </ModalSheet>
    }
}

#[component]
fn DockDialogFace(handle: DockDialogHandle) -> NodeId {
    let DockDialogHandle {
        tab,
        title,
        notice,
        icon,
        size,
        over_dialog,
        focused,
        attention,
        closable,
        close,
        grab,
        drag,
        card,
        header,
        body,
        ..
    } = handle;
    let width = create_memo(move || Size::Custom(size.get().x + 2.0 * PLATE_EDGE.px()));
    let material = create_memo(move || match notice.with(Option::is_some) {
        true => Material::Marked,
        false => Material::Bar,
    });
    let height = title_row();
    let corners = CornerSet::new(true, !closable, false, false);
    let label = create_memo(move || match notice.with(Option::is_some) {
        true => TextColor::Accent,
        false => TextColor::Default,
    });
    let title = create_memo(move || notice.get().unwrap_or_else(|| title.get()));
    let press = beui_components_unstyled::Press::new()
        .on_press(move |press: PointerPress| grab.call(press.pos));
    let gesture = beui_components_unstyled::Drag::new()
        .on_drag(move |press: PointerPress| drag.call(press.pos))
        .press(press);
    view! {
        <Backdrop
            radius={move || match over_dialog.get() {
                true => WINDOW_RADIUS,
                false => Radius::None,
            }}
        >
            <Frame
                @node_ref={&card.frame(BEAK)}
                width=width
                fill=ColorRole::Surface
                border={dialog_outline(focused, create_memo(move || attention.get()))}
                radius=WINDOW_RADIUS
            >
                <List spacing=Space::None>
                    <Interactive
                        presses={gesture.presses()}
                        on_pointer={gesture.on_pointer()}
                        @node_ref=&header
                        @test_id={format!("dock.dialog.{}.header", tab.value())}
                        cursor=beui_view::types::CursorIcon::Move
                    >
                        <List direction=Direction::Horizontal spacing=GAP>
                            <ListItem grow=1.0>
                                <Pane
                                    material
                                    solid=true
                                    height
                                    radius=WINDOW_RADIUS
                                    corners
                                    padding={Padding::horizontal(TAB_PADDING_HORIZONTAL)}
                                >
                                    <List
                                        direction=Direction::Horizontal
                                        align=Align::Center
                                        spacing=TAB_SPACING
                                    >
                                        <Show value={move || icon.with(Option::is_some)}>
                                            <Text color=TextColor::Muted align=TextAlign::Center>
                                                <Icon glyph={icon} />
                                            </Text>
                                        </Show>
                                        <ListItem grow=1.0>
                                            <Text color={label} overflow=Overflow::Ellipsis>
                                                {title}
                                            </Text>
                                        </ListItem>
                                    </List>
                                </Pane>
                            </ListItem>
                            {closable.then(|| view! {
                                <PieceButton
                                    named={format!("dock.dialog.{}.close", tab.value())}
                                    label="Close"
                                    glyph=ICON_X
                                    material=Material::Danger
                                    solid=true
                                    corners={CornerSet::new(false, true, false, false)}
                                    height
                                    on_click={close}
                                />
                            })}
                        </List>
                    </Interactive>
                    <Separator />
                    <ListItem shrink=1.0>
                        <Frame padding=PLATE_EDGE>
                            <Frame
                                radius=PAGE_RADIUS
                                corners={CornerSet::new(false, false, true, true)}
                                clip=true
                            >
                                {body}
                            </Frame>
                        </Frame>
                    </ListItem>
                </List>
            </Frame>
        </Backdrop>
    }
}

#[component]
fn DockBarFace(handle: DockBarHandle) -> NodeId {
    let DockBarHandle {
        vertical,
        icons_only,
        window,
        grip,
        tabs,
        title,
        beside,
        back,
        closable,
        menu,
        close,
        test_prefix,
        ..
    } = handle;
    let close = move || close.call(());
    match vertical {
        true => view! {
            <DockSideBar
                window
                grip
                beside
                back
                tabs
                title
                menu
                closable
                icons_only
                close
                test_prefix
            />
        },
        false => view! {
            <DockTitleBar window grip beside back tabs title menu closable close test_prefix />
        },
    }
}

/// The corners of a bar's tools, those of the bar's end but where its close button is the last
/// piece and has them.
fn tools_corners(corners: CornerSet, closable: Memo<bool>) -> Memo<CornerSet> {
    create_memo(move || match closable.get() {
        true => CornerSet::NONE,
        false => corners,
    })
}

/// A window's or a pane's tabs with what does things to it, one row of pieces.
#[component]
fn DockTitleBar(
    window: bool,
    grip: Option<NodeId>,
    beside: Option<DockBesideHandle>,
    back: Option<DockBackHandle>,
    tabs: Option<NodeId>,
    title: Prop<String>,
    menu: Memo<Vec<MenuNode>>,
    closable: Memo<bool>,
    close: Callback<()>,
    test_prefix: String,
) -> NodeId {
    provide_on_glass(|| true);
    let named = title.clone();
    let corners = match window {
        true => CornerSet::new(false, true, false, false),
        false => CornerSet::NONE,
    };
    let pointer = use_main_pointer();
    let least = create_memo(move || match pointer.get() {
        MainPointer::Fine => 190.0,
        MainPointer::Coarse => 240.0,
    });
    let tools_corners = tools_corners(corners, closable);
    // With no tools either, the rest is the last piece.
    let rest_corners = create_memo(move || match menu.with(Vec::is_empty) {
        true => tools_corners.get(),
        false => CornerSet::NONE,
    });
    let rest = tabs.unwrap_or_else(|| {
        view! {
            <Pane
                material=Material::Chrome
                height={piece_height(|| false)}
                radius=WINDOW_RADIUS
                corners={rest_corners}
                padding={Padding::horizontal(TAB_PADDING_HORIZONTAL)}
            >
                <List direction=Direction::Horizontal align=Align::Center spacing=Space::None>
                    <ListItem grow=1.0>
                        <Text overflow=Overflow::Ellipsis>{title}</Text>
                    </ListItem>
                </List>
            </Pane>
        }
    });
    let height = title_row();
    view! {
        <Frame height>
            <Container>|size: ReadSignal<Vec2>| {
                let (named, test_prefix) = (named.clone(), test_prefix.clone());
                let room = move || match size.get().x {
                    width if width < NAMED_BAR => ToolbarRoom::Named,
                    width if width < ROOMY_BAR => ToolbarRoom::Narrow,
                    _ => ToolbarRoom::Wide,
                };
                // One of its tabs always has room, to be carried or closed by. What goes for it is in
                // the grip's menu too.
                let fits = create_memo(move || size.get().x >= least.get());
                let menu = create_memo(move || match fits.get() {
                    true => menu.get(),
                    false => Vec::new(),
                });
                let closable = create_memo(move || closable.get() && (window || fits.get()));
                view! {
                    <List direction=Direction::Horizontal spacing=GAP>
                        {beside.map(|beside| view! {
                            <DockBeside beside test_prefix={test_prefix.clone()} />
                        })}
                        {grip}
                        {back.map(|back| view! {
                            <DockBack back test_prefix={test_prefix.clone()} />
                        })}
                        <ListItem grow=1.0>{rest}</ListItem>
                        <DockTools
                            menu
                            tab={named.clone()}
                            room
                            corners={tools_corners}
                            test_prefix={test_prefix.clone()}
                        />
                        <DockEnd
                            closable
                            window
                            corners
                            close={close}
                            test_prefix={test_prefix.clone()}
                        />
                    </List>
                }
            }</Container>
        </Frame>
    }
}

/// The same row down a pane's side.
#[component]
fn DockSideBar(
    window: bool,
    grip: Option<NodeId>,
    beside: Option<DockBesideHandle>,
    back: Option<DockBackHandle>,
    tabs: Option<NodeId>,
    title: Prop<String>,
    menu: Memo<Vec<MenuNode>>,
    closable: Memo<bool>,
    icons_only: Memo<bool>,
    close: Callback<()>,
    test_prefix: String,
) -> NodeId {
    provide_on_glass(|| true);
    let (named, ends_named) = (title.clone(), title.clone());
    let ends_prefix = test_prefix.clone();
    let height = title_row();
    let corners = match window {
        true => CornerSet::new(false, false, false, true),
        false => CornerSet::NONE,
    };
    let tools_corners = tools_corners(corners, closable);
    // Its tools and close button follow the grip, or in a column of icons its tabs.
    let menu_in = move |column: bool| {
        create_memo(move || match icons_only.get() == column {
            true => menu.get(),
            false => Vec::new(),
        })
    };
    let closable_in =
        move |column: bool| create_memo(move || icons_only.get() == column && closable.get());
    let rest = tabs.unwrap_or_else(|| {
        view! {
            <Pane material=Material::Chrome padding={Padding::all(BAR_PADDING)}>
                <Text overflow=Overflow::Ellipsis>{title}</Text>
            </Pane>
        }
    });
    view! {
        <List spacing=GAP>
            <Frame height>
                <List direction=Direction::Horizontal spacing=GAP>
                    {beside.map(|beside| view! {
                        <DockBeside beside test_prefix={test_prefix.clone()} />
                    })}
                    {grip}
                    {back.map(|back| view! {
                        <DockBack back test_prefix={test_prefix.clone()} />
                    })}
                    <ListItem grow=1.0>
                        <Pane material=Material::Bar />
                    </ListItem>
                    <DockTools
                        menu={menu_in(false)}
                        tab={named.clone()}
                        room=ToolbarRoom::Narrow
                        test_prefix={test_prefix.clone()}
                    />
                    <DockEnd
                        closable={closable_in(false)}
                        window
                        close={close}
                        test_prefix={test_prefix.clone()}
                    />
                </List>
            </Frame>
            <ListItem grow=1.0>{rest}</ListItem>
            <DockTools
                menu={menu_in(true)}
                tab={ends_named}
                direction=Direction::Vertical
                corners={tools_corners}
                test_prefix={ends_prefix.clone()}
            />
            <DockEnd
                closable={closable_in(true)}
                window
                corners
                close={close}
                test_prefix={ends_prefix}
            />
        </List>
    }
}

/// What the button of back is named, which goes to the page named `beneath`.
pub(crate) fn back_label(beneath: Memo<Option<String>>) -> Memo<String> {
    create_memo(move || {
        let named = beneath.get().filter(|beneath| !beneath.is_empty());
        named.map_or_else(|| "Back".to_owned(), |beneath| format!("Back to {beneath}"))
    })
}

/// Makes the component this is called in the list of the places above a page, to assistive
/// technology.
pub(crate) fn is_location() {
    component_accessibility({
        let mut node = accesskit::Node::new(accesskit::Role::List);
        node.set_label("Location");
        node
    });
}

/// Shows the page that stands beside the panes, a piece of the first pane's row while there is no room
/// for that.
#[component]
fn DockBeside(beside: DockBesideHandle, test_prefix: String) -> DynamicSegment<ListItem> {
    let DockBesideHandle { beside, open } = beside;
    let height = piece_height(|| false);
    view! {
        <Show value={move || beside.with(Option::is_some)}>
            <PieceButton
                named={format!("{test_prefix}.beside")}
                label={create_memo(move || beside.get().unwrap_or_default())}
                glyph=ICON_PANEL_LEFT
                height
                on_click={open}
            />
        </Show>
    }
}

/// What the page that stands beside the panes lies on while it is laid over them.
#[component]
fn DockOverFace(children: NodeId) -> NodeId {
    let border = Border::new(ColorRole::WindowEdge).offset(Stroke::Hairline);
    view! {
        <Pane material=Material::Panel border={Some(border)} fill_insets=true>{children}</Pane>
    }
}

/// Back, a piece of a pane's row while the page there lies over another.
#[component]
fn DockBack(back: DockBackHandle, test_prefix: String) -> DynamicSegment<ListItem> {
    let DockBackHandle { back, go_back } = back;
    let height = piece_height(|| false);
    view! {
        <Show value={move || back.with(Option::is_some)}>
            <PieceButton
                named={format!("{test_prefix}.back")}
                label={back_label(back)}
                glyph=ICON_ARROW_LEFT
                height
                on_click={go_back}
            />
        </Show>
    }
}

/// How many of the `count` places above a page are named in `room`, each given at least `name` of
/// it, where those before them take `menu` for theirs. None where not even that fits.
fn places_named(count: usize, room: f32, name: f32, menu: f32) -> Option<usize> {
    let takes = |named: usize| {
        let menu = if named < count { menu } else { 0.0 };
        named as f32 * name + menu
    };
    let least = usize::from(count == 0);
    let mut named = (least..=count.min(PLACES_NAMED)).rev();
    named.find(|named| takes(*named) <= room)
}

/// How much of its row `path`'s places may take, which are now as wide as `laid`: what the tabs
/// leave with these gone. To the half point, so that what rounding makes of it changes nothing.
fn places_room(path: DockPathHandle, laid: NodeRef) -> Memo<f32> {
    create_memo(move || {
        // Changes as they are laid.
        let spare = path.spare.get();
        let laid = laid.try_get().and_then(|laid| measure(laid).get());
        let taken = laid.map_or(0.0, |laid| laid.width());
        let room = spare + taken - WINDOW_RADIUS.px() - GAP.px();
        ((room * 2.0 + 0.2).floor() / 2.0).max(0.0)
    })
}

/// The last of the places above a page by name, before its own, and those before them in a menu.
#[component]
fn DockPlaces(path: DockPathHandle, named: usize) -> NodeId {
    is_location();
    let DockPathHandle {
        places,
        go_to,
        test_prefix,
        ..
    } = path;
    let test_prefix = test_prefix.get_untracked();
    let places = create_memo(move || places.call(()));
    let menu = create_memo(move || {
        let places = places.get();
        let before = places.len().saturating_sub(named);
        let before = places.into_iter().take(before).enumerate();
        let node = |(at, place): (usize, DockPathPlace)| {
            let go = Action::new(format!("{at}"), place.title, move || go_to.call(at));
            MenuNode::action(&go.glyph(place.icon).detached())
        };
        before.map(node).collect::<Vec<_>>()
    });
    let last = create_memo(move || {
        let places = places.get();
        let first = places.len().saturating_sub(named);
        let last = places.into_iter().enumerate().skip(first);
        last.map(|(at, place)| (at, place.title))
            .collect::<Vec<_>>()
    });
    let menu_prefix = test_prefix.clone();
    view! {
        <Interactive capture_presses=true>
            <AtPlace place=Place::Row>||
                <Frame padding={Padding::new(Space::None, Space::None, Space::Xs, Space::None)}>
                    <List direction=Direction::Horizontal align=Align::Center spacing=Space::Xs>
                        <Show value={move || menu.with(|menu| !menu.is_empty())}>
                            <Button
                                @test_id={menu_prefix.clone()}
                                icon_only=true
                                glyph=ICON_ELLIPSIS
                                label="Places above"
                                menu={view! {
                                    <MenuNodes nodes={menu} test_prefix={menu_prefix.clone()} />
                                }}
                            />
                            <Text color=TextColor::Muted>"/"</Text>
                        </Show>
                        <ForEach value={last}>|(at, title): (usize, String)| {
                            let named = format!("{test_prefix}.{at}");
                            view! {
                                <ListItem shrink=1.0>
                                    <Pressable
                                        @test_id={named}
                                        label={title}
                                        radius=Radius::Mark
                                        on_click={move || go_to.call(at)}
                                    >|handle: unstyled::ButtonHandle|
                                        <DockPlaceName handle />
                                    </Pressable>
                                </ListItem>
                                <Text color=TextColor::Muted>"/"</Text>
                            }
                        }</ForEach>
                    </List>
                </Frame>
            </AtPlace>
        </Interactive>
    }
}

#[component]
fn DockPlaceName(handle: unstyled::ButtonHandle) -> NodeId {
    let unstyled::ButtonHandle {
        hovered,
        focused,
        label,
        ..
    } = handle;
    view! {
        <Text
            color=TextColor::Muted
            underline={move || hovered.get() || focused.get()}
            overflow=Overflow::Ellipsis
        >
            {label}
        </Text>
    }
}

/// The menu of `tab`, a piece of its row. Where a seam is a line none parts them, as a page's own tools
/// join those its tab came with a frame later, and the line would be drawn twice.
#[component]
fn DockTools(
    menu: Memo<Vec<MenuNode>>,
    tab: Prop<String>,
    #[prop(default = ToolbarRoom::Wide)] room: Prop<ToolbarRoom>,
    #[prop(default = Direction::Horizontal)] direction: Direction,
    /// The corners it has of a floating window.
    #[prop(default = CornerSet::NONE)]
    corners: Prop<CornerSet>,
    test_prefix: String,
) -> DynamicSegment<ListItem> {
    let label = tools_label(tab);
    let corners = corners.memo();
    let room = room.memo();
    let lined = use_theme().lined;
    let height = rest_height(direction);
    view! {
        <Show value={move || menu.with(|menu| !menu.is_empty())}>|| {
            let (label, test_prefix) = (label.clone(), test_prefix.clone());
            view! {
                <ListItem gap={move || lined.get().then_some(0.0)}>
                    <Pane
                        material=Material::Chrome
                        height
                        align=Align2::CENTER
                        radius=WINDOW_RADIUS
                        corners
                        clip=true
                    >
                        <Interactive capture_presses=true>
                            <AtPlace place=Place::Title>||
                                <Toolbar label actions=menu room direction test_prefix />
                            </AtPlace>
                        </Interactive>
                    </Pane>
                </ListItem>
            }
        }</Show>
    }
}

fn tools_label(tab: Prop<String>) -> Prop<String> {
    tab.map(|tab| format!("{tab} tools"))
}

/// How high what follows a row's tabs is; what follows them down a sidebar is as high as it is.
fn rest_height(direction: Direction) -> Prop<Length> {
    match direction {
        Direction::Horizontal => piece_height(|| false).into_prop(),
        Direction::Vertical => Prop::Static(Length::INTRINSIC),
    }
}

#[component]
fn DockStrip(handle: DockStripHandle) -> NodeId {
    provide_on_glass(|| true);
    let DockStripHandle {
        direction,
        tabs,
        bare,
        last,
        menu,
        on_scroll,
        test_prefix,
    } = handle;
    let corners = create_memo(move || match (last.get(), direction) {
        (false, _) => CornerSet::NONE,
        (true, Direction::Horizontal) => CornerSet::new(false, true, false, false),
        (true, Direction::Vertical) => CornerSet::new(false, false, false, true),
    });
    // The scroll fades the edge its hidden tabs lie past, seams and all, into the bar. While the
    // tabs are longer than the strip with the room the menu takes, it ends in a menu of every tab,
    // but for a lone one.
    let position = create_signal(None::<ScrollPosition>);
    let room = NodeRef::new();
    let clipped = create_memo(move || {
        let content = position.get().map_or(0.0, |position| position.content);
        let laid = room.try_get().and_then(|room| measure(room).get());
        laid.is_some_and(|laid| content > direction.main(laid.size()))
            && menu.with(|menu| menu.len() > 1)
    });
    let all_tabs = format!("{test_prefix}.all-tabs");
    // With no tabs the scroll takes no room, and the rest of the strip is all of it.
    view! {
        <List @node_ref={&room} direction spacing=GAP>
            <ListItem
                shrink={move || if bare.get() { 0.0 } else { 1.0 }}
                length={move || bare.get().then_some(0.0)}
            >
                <Frame fill=ColorRole::Surface>
                    <Layers>
                        <Scroll
                            direction
                            bar=false
                            on_change={move |now: ScrollPosition| {
                                if position.get_untracked() != Some(now) {
                                    position.set(Some(now));
                                }
                                on_scroll.call(now);
                            }}
                        >
                            <ListItem shrink=1.0>
                                <Pane material=Material::Seam>{tabs}</Pane>
                            </ListItem>
                        </Scroll>
                        <StripCuts direction position />
                    </Layers>
                </Frame>
            </ListItem>
            <ListItem
                grow=1.0
                gap={move || bare.get().then_some(0.0)}
                min={move || match last.get() && !clipped.get() {
                    true => WINDOW_RADIUS.px(),
                    false => 0.0,
                }}
            >
                <Pane
                    material={move || match bare.get() {
                        true => Material::Plate,
                        false => Material::Bar,
                    }}
                    height={rest_height(direction)}
                    radius=WINDOW_RADIUS
                    corners={move || match clipped.get() {
                        true => CornerSet::NONE,
                        false => corners.get(),
                    }}
                />
            </ListItem>
            <Show value={clipped}>
                <PieceMenu
                    label="All tabs"
                    glyph=ICON_CHEVRON_DOWN
                    menu
                    corners
                    height={rest_height(direction)}
                    id={all_tabs.clone()}
                />
            </Show>
        </List>
    }
}

/// Where lines alone tell pieces apart, and so nothing fades: an ellipsis at each edge a strip of
/// tabs is cut at, so that what is left of a title does not read as one.
#[component]
fn StripCuts(direction: Direction, position: Signal<Option<ScrollPosition>>) -> NodeId {
    let lined = use_theme().lined;
    let cut = move |past: fn(ScrollPosition) -> f32| {
        let shown = create_memo(move || {
            lined.get() && position.get().is_some_and(|position| past(position) > 0.5)
        });
        view! {
            <Show value={shown}>
                <Pane
                    material=Material::Bar
                    height={rest_height(direction)}
                    padding={Padding::symmetric(Space::Xs2, Space::None)}
                    align=Align2::CENTER
                >
                    <Text align=TextAlign::Center>
                        <Icon glyph=ICON_ELLIPSIS />
                    </Text>
                </Pane>
            </Show>
        }
    };
    view! {
        <List direction spacing=Space::None>
            {cut(|position| position.offset)}
            <Spacer />
            {cut(|position| position.max_offset() - position.offset)}
        </List>
    }
}

/// A menu of a bar, a piece of it.
#[component]
fn PieceMenu(
    label: &'static str,
    glyph: Glyph,
    menu: Memo<Vec<MenuNode>>,
    #[prop(default = CornerSet::NONE)] corners: Prop<CornerSet>,
    height: Prop<Length>,
    id: String,
) -> NodeId {
    let items = view! {
        <MenuNodes nodes={menu} test_prefix={id.clone()} />
    };
    view! {
        <unstyled::Menu items>||
            <List spacing=Space::None>
                <PieceButton named={id} label glyph opens=unstyled::Opens::Menu corners height />
                <unstyled::MenuPopup>|popup: PopupHandle|
                    <MenuFace popup />
                </unstyled::MenuPopup>
            </List>
        </unstyled::Menu>
    }
}

/// The menu of the page `tab`, in a phone's bar.
#[component]
pub(crate) fn DockMenu(
    menu: Memo<Vec<MenuNode>>,
    tab: Prop<String>,
    test_prefix: String,
) -> DynamicSegment<ListItem> {
    let label = tools_label(tab);
    view! {
        <Show value={move || menu.with(|menu| !menu.is_empty())}>
            <Toolbar
                label={label.clone()}
                actions=menu
                room=ToolbarRoom::Named
                test_prefix={test_prefix.clone()}
            />
        </Show>
    }
}

/// A button that closes the tab, dialog or pane whose bar it is in, without the bar hearing the
/// press.
#[component]
fn CloseButton(
    named: Prop<String>,
    label: &'static str,
    place: Place,
    on_click: Callback<()>,
) -> NodeId {
    view! {
        <Interactive capture_presses=true>
            <AtPlace place>||
                <Button @test_id={named} icon_only=true glyph=ICON_X label on_click />
            </AtPlace>
        </Interactive>
    }
}

/// What a bar ends in while it is `closable`: the button that closes what the bar is of.
#[component]
fn DockEnd(
    closable: Memo<bool>,
    /// Whether it closes a floating window.
    window: bool,
    /// The corners it has of a floating window.
    #[prop(default = CornerSet::NONE)]
    corners: CornerSet,
    close: Callback<()>,
    test_prefix: String,
) -> DynamicSegment<ListItem> {
    let height = piece_height(|| false);
    let material = match window {
        true => Material::Danger,
        false => Material::Chrome,
    };
    view! {
        <Show value={closable}>
            <PieceButton
                named={format!("{test_prefix}.close")}
                label="Close pane"
                glyph=ICON_X
                material
                corners
                height
                on_click={close}
            />
        </Show>
    }
}

/// A button that is a piece of a bar, all of it, as wide as the row is high. A press on it is not
/// the bar's.
#[component]
fn PieceButton(
    named: String,
    label: Prop<String>,
    glyph: Glyph,
    #[prop(default = Material::Chrome)] material: Material,
    opens: Option<unstyled::Opens>,
    #[prop(default = CornerSet::NONE)] corners: Prop<CornerSet>,
    /// Filled where others are glass.
    #[prop(default = false)]
    solid: bool,
    height: Prop<Length>,
    on_click: Callback<()>,
) -> NodeId {
    let row = title_row();
    let corners = corners.memo();
    let height = height.memo();
    view! {
        <Interactive capture_presses=true>
            <unstyled::Button
                @test_id={named}
                icon_only=true
                glyph
                label
                opens
                on_click
            >|handle: unstyled::ButtonHandle| {
                let unstyled::ButtonHandle { hovered, held, focused, glyph, tooltip, .. } = handle;
                view! {
                    <Tooltip label={tooltip}>
                        <Pane
                            material
                            solid
                            hovered={move || hovered.get() || held.get()}
                            focus={focused}
                            width={move || Length::AtLeast(row.get())}
                            height
                            align=Align2::CENTER
                            radius=WINDOW_RADIUS
                            corners
                        >
                            <Text size=TextSize::Small align=TextAlign::Center>
                                <Icon glyph />
                            </Text>
                        </Pane>
                    </Tooltip>
                }
            }</unstyled::Button>
        </Interactive>
    }
}

#[component]
fn DockGrip(handle: DockGripHandle) -> NodeId {
    provide_on_glass(|| true);
    let DockGripHandle {
        floating,
        vertical,
        locked,
    } = handle;
    let height = match vertical {
        true => title_row(),
        false => piece_height(|| false),
    };
    let corners = match floating {
        true => CornerSet::new(true, false, false, false),
        false => CornerSet::NONE,
    };
    let glyph = create_memo(move || match locked.get() {
        true => Some(ICON_LOCK),
        false => Some(ICON_GRIP_VERTICAL),
    });
    view! {
        <Pane
            material=Material::Chrome
            width={use_text_room(GRIP_WIDTH)}
            height
            align=Align::Center
            radius=WINDOW_RADIUS
            corners
        >
            <Text size=TextSize::Small align=TextAlign::Center>
                <Icon glyph color=TextColor::Muted />
            </Text>
        </Pane>
    }
}

#[component]
fn DockSplitterFace(handle: DockSplitterHandle) -> NodeId {
    let DockSplitterHandle {
        direction,
        hovered,
        active,
        focused,
    } = handle;
    // Lit, it is drawn over the seam.
    let lit = create_memo(move || match (active.get(), hovered.get()) {
        (true, _) => ColorRole::Accent,
        (false, true) => ColorRole::TextMuted,
        (false, false) => ColorRole::None,
    });
    let ring = focus_ring(focused);
    let lined = use_theme().lined;
    let scale = pixels_per_point();
    let padding = create_memo(move || {
        // As far as it reaches past the seam, which the line then covers from side to side.
        let reach = PixelGrid::new(scale.get()).snap(SPLITTER_REACH);
        let reach = Space::Custom(match lined.get() {
            true => reach - PAPER_SPILL,
            false => reach,
        });
        match direction {
            Direction::Horizontal => Padding::horizontal(reach),
            Direction::Vertical => Padding::vertical(reach),
        }
    });
    let line = view! {
        <Frame
            fill={move || match lined.get() {
                true => ColorRole::Background,
                false => ColorRole::None,
            }}
        >
            <List direction spacing=Space::None>
                <Show value={lined}>
                    <Spacer />
                </Show>
                <ListItem
                    length={move || lined.get().then_some(Stroke::Hairline.px())}
                    grow={move || match lined.get() {
                        true => 0.0,
                        false => 1.0,
                    }}
                >
                    <Pane material=Material::Seam>
                        <Frame fill={lit} />
                    </Pane>
                </ListItem>
                <Show value={lined}>
                    <Spacer />
                </Show>
            </List>
        </Frame>
    };
    above_embeds(line, Some(AboveEmbeds::Paints));
    let ring_node = view! {
        <Frame padding focus={focused}>{line}</Frame>
    };
    above_embeds(
        ring_node,
        create_memo(move || ring.get().then_some(AboveEmbeds::Paints)),
    );
    ring_node
}

#[component]
fn DockBarBandFace(handle: DockBarBandHandle) -> NodeId {
    let DockBarBandHandle { edge, body } = handle;
    let along = edge.direction();
    let across = along.across();
    let held = view! {
        <Frame>{body}</Frame>
    };
    let line = view! {
        <Separator direction=along length=Length::FILL />
    };
    let parts = match edge {
        DockEdge::Top | DockEdge::Left => [held, line],
        DockEdge::Bottom | DockEdge::Right => [line, held],
    };
    let [first, second] = parts;
    view! {
        <Frame fill=BAND_FILL fill_insets=true @test_id={format!("dock.bar.band.{}", edge.name())}>
            <List direction=across spacing=Space::None>{first}{second}</List>
        </Frame>
    }
}

/// The pane a carried tab or pane would be shown in, over what is there now.
#[component]
fn DockOpening(content: NodeId, shape: Memo<DockPlateShape>) -> NodeId {
    let corners = shape_corners(shape);
    view! {
        <Layers>
            <Frame fill=ColorRole::Background radius=WINDOW_RADIUS corners />
            {content}
            <Frame @test_id={"dock.drop"} border={Border::FOCUS} radius=WINDOW_RADIUS corners />
        </Layers>
    }
}

#[component]
fn DockDragPreview(title: Prop<String>, icons: Memo<Vec<Glyph>>) -> NodeId {
    let height = title_row();
    view! {
        <Frame @test_id={"dock.preview"} opacity=PREVIEW_OPACITY>
            <Pane
                material=Material::Chrome
                solid=true
                border={Border::FOCUS}
                radius=SHOWN_TAB_RADIUS
                corners=CornerSet::ALL
                height
                padding={Padding::horizontal(TAB_PADDING_HORIZONTAL)}
            >
                <List direction=Direction::Horizontal align=Align::Center spacing=TAB_SPACING>
                    <Show value={move || !icons.with(Vec::is_empty)}>
                        <TabIcons icons color=TextColor::Default size=TextSize::Small />
                    </Show>
                    <Text overflow=Overflow::Ellipsis>{title}</Text>
                </List>
            </Pane>
        </Frame>
    }
}

/// What a tab never opened shows in place of its page while it is carried.
#[component]
fn DockUnopened(title: Prop<String>, icons: Memo<Vec<Glyph>>) -> NodeId {
    view! {
        <Frame align=Align::Center padding=AWAY_PADDING @test_id="dock.unopened">
            <List align=Align::Center spacing=AWAY_SPACING>
                <Show value={move || !icons.with(Vec::is_empty)}>
                    <TabIcons icons color=TextColor::Muted size=TextSize::Page />
                </Show>
                <Text align=TextAlign::Center>{title}</Text>
            </List>
        </Frame>
    }
}

fn waiting_test_id(entry: Entry, key: Option<&str>) -> String {
    match (entry, key) {
        (Entry::Tab(_), Some(key)) => format!("dock.tab.{key}.waiting"),
        _ => String::new(),
    }
}

fn close_test_id(key: Option<&str>) -> String {
    key.map_or_else(String::new, |key| format!("dock.tab.{key}.close"))
}
