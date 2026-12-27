use beui_components_styled::place::{AtPlace, Place};
use beui_components_styled::state_shade::StateShade;
use beui_components_unstyled::MenuNode;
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
    DockAwayHandle, DockBarBandHandle, DockBarHandle, DockChromeHandle, DockCurves,
    DockDialogHandle, DockDialogSheetHandle, DockGripHandle, DockPreviewHandle, DockSplitterHandle,
    DockStackHandle, DockStripHandle, DockSwitchHandle, DockSwitcherHandle, DockTabHandle,
};
use beui_components_styled::Picture;
use beui_components_styled::backdrop::Backdrop;
use beui_components_styled::button::Button;
use beui_components_styled::card::BEAK;
use beui_components_styled::context_menu::MenuFace;
use beui_components_styled::count_badge::CountBadge;
use beui_components_styled::sheet::ModalSheet;
use beui_components_styled::text::{Icon, Text, TextColor, TextSize};
use beui_components_styled::theme::{NARROW_WIDTH, PHONE_LANDSCAPE_WIDTH, SHORT_HEIGHT, use_theme};
use beui_components_styled::tokens::{Movement, Padding, Size, Space, Stroke};
use beui_components_styled::toolbar::{Toolbar, ToolbarRoom};
use beui_components_styled::tooltip::Tooltip;
use beui_components_styled::{Length, List, LoadingLate, MenuNodes, Scroll, Separator};
use beui_components_unstyled::Container;
use beui_components_unstyled::PopupHandle;
use beui_dock::styled::BAND_FILL;
use beui_dock::{DockEdge, DockHostLink, DockMode, Entry};
use beui_view::component_ref::ComponentRef;
use beui_view::measure::measure;
use beui_view::primitives::Interactive;
use beui_view::types::Align2;
use beui_view::types::PointerPress;
use beui_view::types::ScrollPosition;
use beui_view::types::Vec2;
use beui_view::types::{Align, Direction, Justify};
use std::rc::Rc;

use beui_view::primitives::Layers;
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::Image;
use beui_view::types::Modifiers;
use beui_view::types::TextAlign;
use beui_view::types::icons::{
    ICON_CHEVRON_DOWN, ICON_GRIP_VERTICAL, ICON_LOCK, ICON_MAXIMIZE, ICON_MINIMIZE, ICON_X,
};
use stack::{DockStackBar, DockSwitcher};
use switch::DockSwitchPanel;

const TAB_PADDING_HORIZONTAL: Space = Space::Md;
const TAB_HEIGHT: Size = Size::Toolbar;
const TAB_RADIUS: Radius = Radius::Tab;
const CARD_RADIUS: Radius = Radius::Lg;
const TAB_SPACING: Space = Space::Md;
const BAR_HEIGHT: f32 = 39.0;
const ROOMY_BAR: f32 = 400.0;
const BAR_PADDING: Space = Space::Xs;
const BAR_SPACING: Space = Space::Xs2;
const BAR_MARGIN: Space = Space::Md;
const GRIP_WIDTH: Size = Size::Xs;
const ICON_SIDEBAR: f32 = TAB_HEIGHT.px() + 2.0 * BAR_PADDING.px();
const PREVIEW_PADDING: Space = Space::Md;
pub const CHROME_BORDER: f32 = CHROME_STROKE.px();
const CHROME_STROKE: Stroke = Stroke::Focus;
const CHROME_PADDING: Space = Space::Xs2;
const RULE: f32 = 1.0;
const SPLITTER_LINE: f32 = 1.0;
const TAB_STRIP_SPACING: Space = Space::Sm;
const SPLITTER_REACH: f32 = 3.0;
const SPLITTER_HELD: f32 = 3.0;
const GROUP_GLYPH: Size = Size::Xs;
pub const WINDOW_CHROME: beui_view::types::Vec2 =
    beui_view::types::Vec2::new(2.0 * CHROME_BORDER, BAR_HEIGHT + 2.0 * CHROME_BORDER + RULE);
const DROP_OPACITY: f32 = 0.25;
const DROP_LABEL_MARGIN: Space = Space::Md;
const DROP_LABEL_PADDING: Padding = Padding::symmetric(Space::Md, Space::Xs);
const AWAY_SPACING: Space = Space::Lg;
const AWAY_PADDING: Space = Space::Xl3;
const PREVIEW_OPACITY: f32 = 0.92;
const WAITING_DOT: Size = Size::Custom(6.0);

const CURVES: DockCurves = DockCurves {
    ease: Movement::Settle.easing(),
    pull: Movement::Pull.spring(),
};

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
    let theme = use_theme();
    let back_shade = create_memo(move || ColorRole::ScrimSoft.resolve(&theme));
    let through = beui_dock::dock_shows_through();
    let fill = create_memo(move || match mode.get() {
        DockMode::Stacked if !through.get() => ColorRole::Background,
        DockMode::Tiled | DockMode::Compact | DockMode::Stacked => ColorRole::None,
    });
    beui_components_unstyled::provide_settle(Movement::Settle.spring());
    view! {
        <dock::DockHost
            layout
            api
            bars
            stack_below=NARROW_WIDTH
            short_below=SHORT_HEIGHT
            short_narrower_than=PHONE_LANDSCAPE_WIDTH
            drag_modifier
            tab_keys
            splitter_thickness=SPLITTER_LINE
            splitter_reach=SPLITTER_REACH
            icon_sidebar_width=ICON_SIDEBAR
            tab_spacing={TAB_STRIP_SPACING.px()}
            back_shade={back_shade}
            menu={|popup: PopupHandle| view! {
                <MenuFace popup />
            }}
            content={move || content.call()}
            frame={move |body: NodeId| view! {
                <Frame fill={fill}>{body}</Frame>
            }}
            fullscreen={move |body: NodeId| view! {
                <Frame fill=ColorRole::Background>{body}</Frame>
            }}
            away={move |handle: DockAwayHandle| view! {
                <DockAwayFace handle />
            }}
            loading={move |late: Memo<bool>| view! {
                <Frame fill=ColorRole::Background>
                    <List spacing=Space::None>
                        <Show value={late}>
                            <ListItem grow=1.0>
                                <LoadingLate label="Opening" />
                            </ListItem>
                        </Show>
                    </List>
                </Frame>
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
            window_border=CHROME_BORDER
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
            preview={move |handle: DockPreviewHandle| {
                let DockPreviewHandle { title, icons, opening, says, .. } = handle;
                match opening {
                    true => view! {
                        <DockOpening title icons says />
                    },
                    false => view! {
                        <List spacing=Space::Xs align=Align::Start>
                            <DockDragPreview title icons />
                            <DropWords says />
                        </List>
                    },
                }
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
            align=Align::Center
            padding=AWAY_PADDING
            @test_id="dock.away"
        >
            <List align=Align::Center spacing=AWAY_SPACING>
                <Text size=TextSize::Xl3 color=TextColor::Muted align=TextAlign::Center>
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
    let DockTabHandle {
        entry,
        title,
        icons,
        picture,
        unread,
        selected,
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
        ..
    } = handle;
    let noticed = create_memo(move || notice.with(Option::is_some));
    let title = create_memo(move || notice.get().unwrap_or_else(|| title.get()));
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
                        vertical
                        selected
                        hovered
                        active
                        focused
                        takes
                        dragged
                        closable
                        waiting
                        noticed
                        waiting_test_id={waiting_test_id(entry, test_key.as_deref())}
                        close_test_id={close_test_id(test_key.as_deref())}
                        close={close}
                        close_label
                    />
                }}
            >
                <DockIconTab
                    title
                    icons
                    picture
                    selected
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

fn tab_fill(
    selected: Memo<bool>,
    hovered: ReadSignal<bool>,
    active: ReadSignal<bool>,
    dragged: Memo<bool>,
    noticed: Memo<bool>,
) -> Memo<ColorRole> {
    create_memo(
        move || match (selected.get(), hovered.get() || active.get(), dragged.get()) {
            (_, _, true) => ColorRole::AccentSoft,
            _ if noticed.get() => ColorRole::AccentSoft,
            (true, _, false) => ColorRole::Control,
            (false, true, false) => ColorRole::State(StateShade::Hover),
            (false, false, false) => ColorRole::Surface,
        },
    )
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
    selected: Memo<bool>,
    hovered: ReadSignal<bool>,
    active: ReadSignal<bool>,
    focused: ReadSignal<bool>,
    takes: Memo<bool>,
    dragged: Memo<bool>,
    waiting: Memo<bool>,
    noticed: Memo<bool>,
) -> NodeId {
    let fill = tab_fill(selected, hovered, active, dragged, noticed);
    let label = create_memo(
        move || match (waiting.get() || noticed.get(), selected.get()) {
            (true, _) => TextColor::Accent,
            (false, true) => TextColor::Default,
            (false, false) => TextColor::Muted,
        },
    );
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
            <Frame
                fill={fill}
                radius=TAB_RADIUS
                width=TAB_HEIGHT
                height=TAB_HEIGHT
                align=Align::Center
                focus={focused}
                border={taking(takes)}
            >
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
        </Tooltip>
    }
}

/// The icons of a tab's documents, side by side.
#[component]
fn TabIcons(
    icons: Memo<Vec<Glyph>>,
    color: Prop<TextColor>,
    #[prop(default = TextSize::Base)] size: TextSize,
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
    title: Prop<String>,
    icons: Memo<Vec<Glyph>>,
    picture: Memo<Option<Image>>,
    unread: Memo<u32>,
    vertical: bool,
    selected: Memo<bool>,
    hovered: ReadSignal<bool>,
    active: ReadSignal<bool>,
    focused: ReadSignal<bool>,
    takes: Memo<bool>,
    dragged: Memo<bool>,
    closable: Memo<bool>,
    waiting: Memo<bool>,
    noticed: Memo<bool>,
    waiting_test_id: String,
    close_test_id: String,
    close: Callback<()>,
    close_label: &'static str,
) -> NodeId {
    let fill = tab_fill(selected, hovered, active, dragged, noticed);
    let label = create_memo(move || match (noticed.get(), selected.get()) {
        (true, _) => TextColor::Accent,
        (false, true) => TextColor::Default,
        (false, false) => TextColor::Muted,
    });
    let shows_picture = create_memo(move || picture.with(Option::is_some));
    let (title_grow, title_shrink) = match vertical {
        true => (1.0, 0.0),
        false => (0.0, 1.0),
    };
    view! {
        <Frame
            fill={fill}
            radius=TAB_RADIUS
            height=TAB_HEIGHT
            padding={Padding::horizontal(TAB_PADDING_HORIZONTAL)}
            focus={focused}
            border={taking(takes)}
        >
            <List direction=Direction::Horizontal align=Align::Center spacing=TAB_SPACING>
                <Show value={move || !shows_picture.get() && !icons.with(Vec::is_empty)}>
                    <TabIcons icons color={label} />
                </Show>
                <Show value={shows_picture}>
                    <TabPicture picture={picture} />
                </Show>
                <ListItem grow=title_grow shrink=title_shrink>
                    <Text color={label} overflow=Overflow::Ellipsis>{title}</Text>
                </ListItem>
                <Show value={move || unread.get() > 0}>
                    <Tooltip label={move || format!("{} unread", unread.get())}>
                        <CountBadge count={unread} />
                    </Tooltip>
                </Show>
                <Show value={waiting}>
                    <Frame
                        @test_id={waiting_test_id.clone()}
                        width=WAITING_DOT
                        height=WAITING_DOT
                        radius=Radius::Full
                        fill=ColorRole::Accent
                    />
                </Show>
                <Show value={closable}>
                    <CloseButton
                        named={close_test_id.clone()}
                        label={close_label}
                        place=Place::Row
                        on_click={close}
                    />
                </Show>
            </List>
        </Frame>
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
        floating,
        barred,
        focused,
        see_through,
        content,
    } = handle;
    let framed = barred && floating;
    let fill = create_memo(move || match see_through.get() {
        true => ColorRole::None,
        false => ColorRole::Background,
    });
    let outline = create_memo(move || {
        framed.then(|| {
            let color = match focused.get() {
                true => ColorRole::Accent,
                false => ColorRole::Border,
            };
            Border::new(color).width(CHROME_STROKE)
        })
    });
    let border = match framed {
        true => CHROME_PADDING,
        false => Space::None,
    };
    view! {
        <Frame
            fill={fill}
            border=outline
            radius={if framed { Radius::Lg } else { Radius::None }}
            padding=border
        >
            {content}
        </Frame>
    }
}

fn dialog_outline(focused: Memo<bool>, attention: Memo<bool>) -> Memo<Option<Border>> {
    create_memo(move || {
        let color = match (attention.get(), focused.get()) {
            (true, _) => ColorRole::Danger,
            (false, true) => ColorRole::Accent,
            (false, false) => ColorRole::Border,
        };
        Some(Border::new(color).width(CHROME_STROKE))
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
        <ModalSheet open on_close={close} on_outside={outside}>||
            <List spacing=Space::Md @test_id={format!("dock.dialog.{}.sheet", tab.value())}>
                <Frame padding={Padding::horizontal(Space::Xl)}>
                    <Text size=TextSize::Lg>{title}</Text>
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
    let width = create_memo(move || Size::Custom(size.get().x + 2.0 * CHROME_BORDER));
    let header_fill = create_memo(move || match notice.with(Option::is_some) {
        true => ColorRole::AccentSoft,
        false => ColorRole::None,
    });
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
                true => CARD_RADIUS,
                false => Radius::None,
            }}
        >
            <Frame
                @node_ref={&card.frame(BEAK)}
                width=width
                fill=ColorRole::Surface
                border={dialog_outline(focused, create_memo(move || attention.get()))}
                radius=CARD_RADIUS
                padding=CHROME_PADDING
            >
                <List spacing=Space::None>
                    <Interactive
                        presses={gesture.presses()}
                        on_pointer={gesture.on_pointer()}
                        @node_ref=&header
                        @test_id={format!("dock.dialog.{}.header", tab.value())}
                        cursor=beui_view::types::CursorIcon::Move
                    >
                        <Frame
                            fill={header_fill}
                            radius=Radius::Md
                            height=TAB_HEIGHT
                            padding={Padding::horizontal(TAB_PADDING_HORIZONTAL)}
                        >
                            <List
                                direction=Direction::Horizontal
                                align=Align::Center
                                spacing=TAB_SPACING
                            >
                                <Show value={move || icon.with(Option::is_some)}>
                                    <Text
                                        size=TextSize::Sm
                                        color=TextColor::Muted
                                        align=TextAlign::Center
                                    >
                                        <Icon glyph={icon} />
                                    </Text>
                                </Show>
                                <ListItem grow=1.0>
                                    <Text color={label} overflow=Overflow::Ellipsis>{title}</Text>
                                </ListItem>
                                {closable.then(|| view! {
                                    <CloseButton
                                        named={format!("dock.dialog.{}.close", tab.value())}
                                        label="Close"
                                        place=Place::Row
                                        on_click={close}
                                    />
                                })}
                            </List>
                        </Frame>
                    </Interactive>
                    {body}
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
        grip,
        tabs,
        title,
        vacant,
        closable,
        menu,
        close,
        test_prefix,
        ..
    } = handle;
    let close = move || close.call(());
    match vertical {
        true => view! {
            <DockSideBar grip tabs title vacant menu closable icons_only close test_prefix />
        },
        false => view! {
            <DockTitleBar grip tabs title vacant menu closable close test_prefix />
        },
    }
}

#[component]
fn DockTitleBar(
    grip: NodeId,
    tabs: Option<NodeId>,
    title: Prop<String>,
    vacant: Memo<bool>,
    menu: Memo<Vec<MenuNode>>,
    closable: Memo<bool>,
    close: Callback<()>,
    test_prefix: String,
) -> NodeId {
    let titled = tabs.is_none();
    let fill = bar_fill(vacant);
    let rule = bar_rule(vacant);
    let trailing = create_memo(move || {
        let actions = closable.get() || menu.with(|menu| !menu.is_empty());
        Padding::new(
            match actions && titled {
                true => BAR_SPACING,
                false => Space::None,
            },
            Space::None,
            match actions || titled {
                true => BAR_PADDING,
                false => Space::None,
            },
            Space::None,
        )
    });
    view! {
        <List spacing=Space::None>
            <Frame
                fill={fill}
                height={Size::Custom(BAR_HEIGHT)}
                padding={Padding::new(BAR_PADDING, Space::None, Space::None, Space::None)}
                align={Align2::new(Align::Stretch, Align::Center)}
            >
                <Container>|size: ReadSignal<Vec2>| {
                    let menu_prefix = test_prefix.clone();
                    let room = move || match size.get().x < ROOMY_BAR {
                        true => ToolbarRoom::Narrow,
                        false => ToolbarRoom::Wide,
                    };
                    let tab = title.clone();
                    view! {
                        <List
                            direction=Direction::Horizontal
                            align=Align::Center
                            spacing=BAR_SPACING
                        >
                            {grip}
                            {tabs.map(|tabs| view! {
                                <ListItem grow=1.0 gap=0.0>{tabs}</ListItem>
                            })}
                            {titled.then(|| view! {
                                <ListItem grow=1.0>
                                    <Text overflow=Overflow::Ellipsis>{title.clone()}</Text>
                                </ListItem>
                            })}
                            <ListItem gap=0.0>
                                <Frame padding={trailing}>
                                    <List
                                        direction=Direction::Horizontal
                                        align=Align::Center
                                        spacing=BAR_SPACING
                                    >
                                        <DockMenu menu tab room test_prefix=menu_prefix />
                                        <DockClose
                                            closable
                                            close={close}
                                            test_prefix={test_prefix.clone()}
                                        />
                                    </List>
                                </Frame>
                            </ListItem>
                        </List>
                    }
                }</Container>
            </Frame>
            <Frame fill={rule} height={Size::Custom(RULE)} />
        </List>
    }
}

#[component]
fn DockSideBar(
    grip: NodeId,
    tabs: Option<NodeId>,
    title: Prop<String>,
    vacant: Memo<bool>,
    menu: Memo<Vec<MenuNode>>,
    closable: Memo<bool>,
    icons_only: Memo<bool>,
    close: Callback<()>,
    test_prefix: String,
) -> NodeId {
    let titled = tabs.is_none();
    let fill = bar_fill(vacant);
    let header = create_memo(move || match icons_only.get() {
        true => Justify::Center,
        false => Justify::SpaceBetween,
    });
    let narrow = test_prefix.clone();
    let column = test_prefix;
    let named = title.clone();
    let column_named = title.clone();
    let trailing = create_memo(move || match titled || icons_only.get() {
        true => Padding::horizontal(BAR_PADDING).bottom(BAR_PADDING),
        false => Padding::horizontal(BAR_PADDING),
    });
    let after_tabs_gap = match titled {
        true => None,
        false => Some(0.0),
    };
    view! {
        <List direction=Direction::Horizontal spacing=Space::None>
            <ListItem grow=1.0>
                <Frame fill={fill}>
                    <List spacing=BAR_SPACING>
                        <Frame padding={Padding::all(BAR_PADDING).bottom(Space::None)}>
                            <List
                                direction=Direction::Horizontal
                                align=Align::Center
                                justify={header}
                                spacing=BAR_SPACING
                            >
                                {grip}
                                <Show value={move || !icons_only.get()}>|| {
                                    let (tab, test_prefix) = (named.clone(), narrow.clone()); view! {
                                        <List
                                            direction=Direction::Horizontal
                                            align=Align::Center
                                            spacing=BAR_SPACING
                                        >
                                            <DockMenu
                                                menu
                                                tab
                                                room=ToolbarRoom::Narrow
                                                test_prefix={test_prefix.clone()}
                                            />
                                            <DockClose closable close={close} test_prefix />
                                        </List>
                                    }
                                }</Show>
                            </List>
                        </Frame>
                        {tabs.map(|tabs| view! {
                            <ListItem grow=1.0 gap=0.0>{tabs}</ListItem>
                        })}
                        <ListItem gap=after_tabs_gap>
                            <Frame padding={trailing}>
                                <List spacing=BAR_SPACING>
                                    {titled.then(|| view! {
                                        <Text overflow=Overflow::Ellipsis>{title}</Text>
                                    })}
                                    <Show value={icons_only}>|| {
                                        let (tab, test_prefix) = (column_named.clone(), column.clone()); view! {
                                            <List align=Align::Center spacing=BAR_SPACING>
                                                <DockMenu
                                                    menu
                                                    tab
                                                    direction=Direction::Vertical
                                                    test_prefix={test_prefix.clone()}
                                                />
                                                <DockClose closable close={close} test_prefix />
                                            </List>
                                        }
                                    }</Show>
                                </List>
                            </Frame>
                        </ListItem>
                    </List>
                </Frame>
            </ListItem>
        </List>
    }
}

#[component]
fn DockStrip(handle: DockStripHandle) -> NodeId {
    let DockStripHandle {
        direction,
        tabs,
        menu,
        test_prefix,
    } = handle;
    let strip = match direction {
        Direction::Horizontal => view! {
            <Frame
                height={Size::Custom(BAR_HEIGHT)}
                padding={Padding::new(BAR_SPACING, Space::None, BAR_PADDING, Space::None)}
                align={Align2::new(Align::Start, Align::Center)}
            >
                {tabs}
            </Frame>
        },
        Direction::Vertical => view! {
            <Frame padding={Padding::new(BAR_PADDING, BAR_SPACING, BAR_PADDING, BAR_PADDING)}>
                {tabs}
            </Frame>
        },
    };
    // The scroll fades the edge its hidden tabs lie past, and while the tabs are longer than the
    // strip with the room the menu takes, it ends in a menu of every tab, but for a lone one.
    let content = create_signal(0.0);
    let room = NodeRef::new();
    let clipped = create_memo(move || {
        let content = content.get();
        let laid = room.try_get().and_then(|room| measure(room).get());
        laid.is_some_and(|laid| content > direction.main(laid.size()))
            && menu.with(|menu| menu.len() > 1)
    });
    let all_tabs = format!("{test_prefix}.all-tabs");
    // A gap between the strip's cut edge and the menu, so a tab cut there never reads as part
    // of the button.
    let apart = match direction {
        Direction::Horizontal => Padding::new(Space::Xs, Space::None, Space::None, Space::None),
        Direction::Vertical => Padding::new(Space::None, Space::Xs, Space::None, Space::None),
    };
    view! {
        <List @node_ref={&room} direction align=Align::Center spacing=Space::None>
            <ListItem grow=1.0 shrink=1.0>
                <Scroll
                    direction
                    on_change={move |position: ScrollPosition| {
                        if content.get_untracked() != position.content {
                            content.set(position.content);
                        }
                    }}
                >
                    <ListItem shrink=1.0>{strip}</ListItem>
                </Scroll>
            </ListItem>
            <Show value={clipped}>
                <AllTabs menu apart id={all_tabs.clone()} />
            </Show>
        </List>
    }
}

/// The menu a clipped strip ends in, `apart` from the strip's cut edge.
#[component]
fn AllTabs(menu: Memo<Vec<MenuNode>>, apart: Padding, id: String) -> NodeId {
    let items = id.clone();
    view! {
        <Frame padding={apart}>
            <Interactive capture_presses=true>
                <AtPlace place=Place::Bar>||
                    <Button
                        icon_only=true
                        @test_id={id}
                        label="All tabs"
                        glyph=ICON_CHEVRON_DOWN
                        menu={view! {
                            <MenuNodes nodes={menu} test_prefix={items} />
                        }}
                    />
                </AtPlace>
            </Interactive>
        </Frame>
    }
}

/// The menu of `tab`, in its bar.
#[component]
pub(crate) fn DockMenu(
    menu: Memo<Vec<MenuNode>>,
    tab: Prop<String>,
    #[prop(default = ToolbarRoom::Wide)] room: Prop<ToolbarRoom>,
    #[prop(default = Direction::Horizontal)] direction: Direction,
    test_prefix: String,
) -> DynamicSegment<ListItem> {
    let label = tab.map(|tab| format!("{tab} tools"));
    let room = create_memo(move || room.get());
    view! {
        <Show value={move || menu.with(|menu| !menu.is_empty())}>
            <Toolbar
                label={label.clone()}
                actions=menu
                room={room}
                direction
                test_prefix={test_prefix.clone()}
            />
        </Show>
    }
}

/// A button that closes the tab, dialog or pane whose bar it is in, without the bar hearing the
/// press.
#[component]
fn CloseButton(named: String, label: &'static str, place: Place, on_click: Callback<()>) -> NodeId {
    view! {
        <Interactive capture_presses=true>
            <AtPlace place>||
                <Button @test_id={named} icon_only=true glyph=ICON_X label on_click />
            </AtPlace>
        </Interactive>
    }
}

#[component]
fn DockClose(
    closable: Memo<bool>,
    close: Callback<()>,
    test_prefix: String,
) -> DynamicSegment<ListItem> {
    view! {
        <Show value={closable}>
            <CloseButton
                named={format!("{test_prefix}.close")}
                label="Close pane"
                place=Place::Bar
                on_click={close}
            />
        </Show>
    }
}

#[component]
fn DockGrip(handle: DockGripHandle) -> NodeId {
    let DockGripHandle {
        focused, locked, ..
    } = handle;
    let color = create_memo(move || match focused.get() {
        true => TextColor::Muted,
        false => TextColor::Faint,
    });
    let glyph = create_memo(move || match locked.get() {
        true => Some(ICON_LOCK),
        false => Some(ICON_GRIP_VERTICAL),
    });
    view! {
        <Frame width=GRIP_WIDTH height=TAB_HEIGHT align=Align::Center>
            <Text size=TextSize::Sm color={color} align=TextAlign::Center>
                <Icon glyph />
            </Text>
        </Frame>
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
    let lit = create_memo(move || active.get() || hovered.get());
    let line = create_memo(move || match (active.get(), hovered.get()) {
        (true, _) => ColorRole::Accent,
        (false, true) => ColorRole::TextMuted,
        (false, false) => ColorRole::Border,
    });
    let padding = create_memo(move || {
        let side = match lit.get() {
            true => (SPLITTER_REACH - SPLITTER_HELD / 2.0 + SPLITTER_LINE / 2.0).max(0.0),
            false => SPLITTER_REACH,
        };
        match direction {
            Direction::Horizontal => Padding::horizontal(Space::Custom(side)),
            Direction::Vertical => Padding::vertical(Space::Custom(side)),
        }
    });
    let ring = focus_ring(focused);
    let line = view! {
        <Frame fill={line} />
    };
    above_embeds(line, Some(AboveEmbeds::Paints));
    let ring_node = view! {
        <Frame padding={padding} focus={focused}>{line}</Frame>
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
        <Frame fill=BAND_FILL @test_id={format!("dock.bar.band.{}", edge.name())}>
            <List direction=across spacing=Space::None>{first}{second}</List>
        </Frame>
    }
}

/// A carried tab or pane over a place, drawn the size of the pane it would open there, its
/// tab at the top and, in its middle, words for which place it is.
#[component]
fn DockOpening(title: Memo<String>, icons: Memo<Vec<Glyph>>, says: Memo<Option<String>>) -> NodeId {
    view! {
        <Layers>
            <Frame fill=ColorRole::Accent radius=Radius::Md opacity=DROP_OPACITY />
            <Frame @test_id={"dock.drop"} border={Border::FOCUS} radius=Radius::Md>
                <Frame align=Align2::START padding=DROP_LABEL_MARGIN>
                    <DockDragPreview title icons />
                </Frame>
            </Frame>
            <Frame align=Align2::CENTER padding=DROP_LABEL_MARGIN>
                <DropWords says />
            </Frame>
        </Layers>
    }
}

/// Which place a carried tab or pane is over, in words, where it has some.
#[component]
fn DropWords(says: Memo<Option<String>>) -> NodeId {
    view! {
        <List spacing=Space::None>
            <Show value={says}>|words: ReadSignal<String>|
                <Frame
                    fill=ColorRole::Accent
                    radius=Radius::Md
                    padding=DROP_LABEL_PADDING
                    @test_id="dock.drop.label"
                >
                    <Text color=TextColor::OnAccent overflow=Overflow::Ellipsis>{words}</Text>
                </Frame>
            </Show>
        </List>
    }
}

#[component]
fn DockDragPreview(title: Prop<String>, icons: Memo<Vec<Glyph>>) -> NodeId {
    view! {
        <Frame
            @test_id={"dock.preview"}
            opacity=PREVIEW_OPACITY
            fill=ColorRole::Control
            border={Border::FOCUS}
            radius=TAB_RADIUS
            height=TAB_HEIGHT
            padding={Padding::horizontal(PREVIEW_PADDING)}
        >
            <List direction=Direction::Horizontal align=Align::Center spacing=TAB_SPACING>
                <Show value={move || !icons.with(Vec::is_empty)}>
                    <TabIcons icons color=TextColor::Default size=TextSize::Sm />
                </Show>
                <Text overflow=Overflow::Ellipsis>{title}</Text>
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

fn bar_fill(vacant: Memo<bool>) -> Memo<ColorRole> {
    create_memo(move || match vacant.get() {
        true => ColorRole::Background,
        false => ColorRole::Surface,
    })
}

fn bar_rule(vacant: Memo<bool>) -> Memo<ColorRole> {
    create_memo(move || match vacant.get() {
        true => ColorRole::Background,
        false => ColorRole::Border,
    })
}
