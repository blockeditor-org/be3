use beui_components_styled::frame::{Border, ColorRole, Frame, Radius};
use beui_components_styled::place::{AtPlace, Place};
use beui_components_styled::state_shade::StateShade;
use beui_components_unstyled::Action;
use beui_view::types::{AboveEmbeds, Overflow, Sides};

use crate::styled::DockMenu;
use crate::unstyled::{DockStackHandle, DockStackPage, DockSwitcherCardHandle, DockSwitcherHandle};
use beui_components_styled::action_row::ActionRow;
use beui_components_styled::button::Button;
use beui_components_styled::empty_state::EmptyState;
use beui_components_styled::pressable::Pressable;
use beui_components_styled::sheet::ModalSheet;
use beui_components_styled::text::{Icon, Text, TextColor, TextSize, TextStyle};
use beui_components_styled::theme::{ThemeKind, use_theme};
use beui_components_styled::tokens::{Padding, Size, Space, Stroke};
use beui_components_styled::toolbar::ToolbarRoom;
use beui_components_styled::{Grid, List};
use beui_components_unstyled as unstyled;
use beui_components_unstyled::title_action;
use beui_dock::TabId;
use beui_view::primitives::{Interactive, Layers};
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::Align2;
use beui_view::types::Track;
use beui_view::types::icons::{
    Glyph, ICON_ARROW_LEFT, ICON_CHEVRON_DOWN, ICON_ELLIPSIS_VERTICAL, ICON_X,
};
use beui_view::types::{Align, Direction, TextAlign};

/// What the bar leaves around it, over the page.
const BAR_MARGIN: Space = Space::Md;
/// How far below it a page begins at rest.
const BAR_CLEAR: Space = Space::Xs;
const BAR_PADDING: Space = Space::Xs;
/// Where the page fades out: from so far above the bar's edge, over which it is gone, to so far
/// behind it, where only the bar's round ends show it.
const FADE_ABOVE: Space = Space::Xs2;
const FADE_BEHIND: Space = Space::Md;
/// What its round ends keep of what it holds.
const BAR_ENDS: Space = Space::Md;
const BAR_SPACING: Space = Space::Xs2;
const TITLE_PADDING: Space = Space::Md;
const TITLE_SPACING: Space = Space::Md;
const SHEET_PADDING: Space = Space::Lg;
const COUNT_SIDE: Size = Size::Custom(22.0);
const COUNT_TARGET: Size = Size::Xl;
const COUNT_RADIUS: Radius = Radius::Md;
const COUNT_TARGET_RADIUS: Radius = Radius::Lg;
const COUNT_OUTLINE: Stroke = Stroke::Focus;
const CARD_SPACING: Space = Space::Md;
const CARD_HEIGHT: Size = Size::Custom(96.0);
const CARD_PADDING: Space = Space::Sm;
const CARD_PADDING_ENDS: Space = Space::Xs;
const CARD_OUTLINE: Stroke = Stroke::Focus;
const CARD_LINES: Space = Space::Sm;

#[component]
pub(crate) fn DockStackBar(handle: DockStackHandle) -> NodeId {
    let DockStackHandle {
        page,
        beneath,
        beneath_page,
        cover,
        offered,
        back,
        open_switcher,
    } = handle;
    let below = create_signal(None::<DockStackPage>);
    // An arrow that both pages have stays as it is.
    let kept = create_memo(move || {
        below
            .get()
            .is_some_and(|below| page.backward.get() && below.backward.get())
    });
    let arrow = create_memo(move || match kept.get() {
        true => 1.0,
        false => cover.get(),
    });
    let uncovered = create_memo(move || 1.0 - cover.get());
    let arrow_below = create_memo(move || match kept.get() {
        true => 0.0,
        false => uncovered.get(),
    });
    let theme = use_theme().kind;
    let fade = create_memo(move || match theme.get() {
        ThemeKind::EPaper => Sides::ZERO,
        _ => Sides::ZERO.bottom(FADE_ABOVE.px() + FADE_BEHIND.px()),
    });
    // Over the page lie what it fades into above the bar, where a phone's clock is too, and the bar,
    // which takes what is pressed between its buttons.
    let [over, slab] = std::array::from_fn(|_| NodeRef::new());
    let built = view! {
        <Layers>
            <List spacing=Space::None>
                <ListItem length={BAR_MARGIN.px() + FADE_BEHIND.px()}>
                    <Frame
                        @node_ref=&over
                        fill=ColorRole::Background
                        fill_insets=true
                        fade_edges={fade}
                        inert=true
                        @test_id={"dock.stack.fade"}
                    />
                </ListItem>
            </List>
            <Frame padding={Padding::all(BAR_MARGIN).bottom(BAR_CLEAR)}>
                <Interactive press_focus=false>
                    <Frame
                        @node_ref=&slab
                        fill=ColorRole::Surface
                        border={Border::new(ColorRole::Border)}
                        radius=Radius::Full
                        padding={Padding::symmetric(BAR_ENDS, BAR_PADDING)}
                        @test_id={"dock.stack"}
                    >
                        <List direction=Direction::Horizontal align=Align::Center spacing=BAR_SPACING>
                            <ListItem grow=1.0>
                                <Layers>
                                    <Dynamic value={beneath} fallback=()>|tab: TabId| {
                                        let page = beneath_page.call(tab);
                                        below.set(Some(page));
                                        on_cleanup(move || below.set(None));
                                        view! {
                                            <Frame inert=true>
                                                <DockStackFace
                                                    page
                                                    back
                                                    arrow={arrow_below}
                                                    named={uncovered}
                                                    offered={uncovered}
                                                />
                                            </Frame>
                                        }
                                    }</Dynamic>
                                    <DockStackFace page back arrow named={cover} offered />
                                </Layers>
                            </ListItem>
                            <DockTabCount page below={below.read_only()} cover on_click={open_switcher} />
                        </List>
                    </Frame>
                </Interactive>
            </Frame>
        </Layers>
    };
    for over in [over, slab] {
        above_embeds(over.get(), Some(AboveEmbeds::Paints));
    }
    built
}

/// What the bar holds of one page: back as far as `arrow` says, its name as far as `named`, and its
/// menu as far as `offered`.
#[component]
fn DockStackFace(
    page: DockStackPage,
    back: Callback<()>,
    arrow: Memo<f32>,
    named: Memo<f32>,
    offered: Memo<f32>,
) -> NodeId {
    let DockStackPage {
        title,
        notice,
        icon,
        backward,
        menu,
        ..
    } = page;
    let action = create_memo(move || menu.with(|nodes| title_action(nodes)));
    let noticed = create_memo(move || notice.with(Option::is_some));
    let title = create_memo(move || notice.get().unwrap_or_else(|| title.get()));
    let titled = create_memo(move || action.with(Option::is_some));
    view! {
        <List direction=Direction::Horizontal align=Align::Center spacing=BAR_SPACING>
            <Show value={backward}>
                <Frame opacity={arrow}>
                    <AtPlace place=Place::Line>||
                        <Button
                            icon_only=true
                            @test_id={"dock.back"}
                            glyph=ICON_ARROW_LEFT
                            label="Back"
                            on_click={back}
                        />
                    </AtPlace>
                </Frame>
            </Show>
            <ListItem grow=1.0>
                <Frame opacity={named}>
                    <List spacing=Space::None>
                        <Show
                            value={titled}
                            fallback={move || view! {
                                <Frame padding={Padding::horizontal(TITLE_PADDING)}>
                                    <DockTitle title icon noticed cue={create_memo(|| None)} />
                                </Frame>
                            }}
                        >
                            <DockTitleButton action title icon noticed />
                        </Show>
                    </List>
                </Frame>
            </ListItem>
            <Frame opacity={offered}>
                <List direction=Direction::Horizontal align=Align::Center spacing=BAR_SPACING>
                    <DockMenu
                        menu
                        tab={title}
                        room=ToolbarRoom::Phone
                        test_prefix={"dock".to_owned()}
                    />
                </List>
            </Frame>
        </List>
    }
}

#[component]
fn DockTitleButton(
    action: Memo<Option<Action>>,
    title: Memo<String>,
    icon: Memo<Option<Glyph>>,
    noticed: Memo<bool>,
) -> NodeId {
    let disabled = create_memo(move || {
        action.with(|action| action.as_ref().is_none_or(|action| !action.enabled().get()))
    });
    let label = create_memo(move || {
        action.with(|action| {
            action
                .as_ref()
                .map(|action| action.label().get())
                .unwrap_or_default()
        })
    });
    // What a tap does, after the title: the action's own glyph (a pencil for Rename), so the
    // title reads as renamable rather than as a menu.
    let cue = create_memo(move || match disabled.get() {
        true => None,
        false => action.with(|action| {
            action
                .as_ref()
                .map(|action| action.glyph().get().unwrap_or(ICON_CHEVRON_DOWN))
        }),
    });
    view! {
        <unstyled::Button
            @test_id={"dock.title"}
            label
            disabled
            on_click={move || {
                if let Some(action) = action.get_untracked() {
                    action.run();
                }
            }}
        >|handle: unstyled::ButtonHandle| {
            let unstyled::ButtonHandle { hovered, focused, .. } = handle;
            let fill = create_memo(move || match hovered.get() && !disabled.get() {
                true => ColorRole::State(StateShade::Hover),
                false => ColorRole::None,
            });
            view! {
                <Frame
                    fill={fill}
                    radius=COUNT_TARGET_RADIUS
                    focus={focused}
                    height=COUNT_TARGET
                    padding={Padding::horizontal(TITLE_PADDING)}
                    align={Align2::new(Align::Stretch, Align::Center)}
                >
                    <DockTitle title icon noticed cue />
                </Frame>
            }
        }</unstyled::Button>
    }
}

#[component]
fn DockTitle(
    title: Memo<String>,
    icon: Memo<Option<Glyph>>,
    noticed: Memo<bool>,
    cue: Memo<Option<Glyph>>,
) -> NodeId {
    let label = create_memo(move || match noticed.get() {
        true => TextColor::Accent,
        false => TextColor::Default,
    });
    view! {
        <List direction=Direction::Horizontal align=Align::Center spacing=TITLE_SPACING>
            <Show value={move || icon.with(Option::is_some)}>
                <Text color=TextColor::Accent align=TextAlign::Center>
                    <Icon glyph={icon} />
                </Text>
            </Show>
            <ListItem shrink=1.0>
                <Text color={label} overflow=Overflow::Ellipsis>{title}</Text>
            </ListItem>
            <Show value={move || cue.with(Option::is_some)}>
                <Text color=TextColor::Muted align=TextAlign::Center @test_id={"dock.title.cue"}>
                    <Icon glyph={cue} />
                </Text>
            </Show>
        </List>
    }
}

#[component]
fn DockTabCount(
    page: DockStackPage,
    below: ReadSignal<Option<DockStackPage>>,
    cover: Memo<f32>,
    on_click: Callback<()>,
) -> NodeId {
    let count = page.open_tabs;
    // The count of the page beneath, where it is another.
    let other = create_memo(move || {
        below
            .get()
            .map(|below| below.open_tabs.get())
            .filter(|below| *below != count.get())
    });
    let named = create_memo(move || match other.get() {
        Some(_) => cover.get(),
        None => 1.0,
    });
    let uncovered = create_memo(move || 1.0 - cover.get());
    let number = move |count: usize, opacity: Memo<f32>| {
        view! {
            <Frame opacity={opacity} align=Align::Center>
                <Text size=TextSize::Sm align=TextAlign::Center>{count.to_string()}</Text>
            </Frame>
        }
    };
    view! {
        <unstyled::Button
            @test_id={"dock.switch"}
            label={page.switch_label}
            on_click={on_click}
        >|handle: unstyled::ButtonHandle| {
            let unstyled::ButtonHandle { hovered, focused, .. } = handle;
            let fill = create_memo(move || match hovered.get() {
                true => ColorRole::State(StateShade::Hover),
                false => ColorRole::None,
            });
            view! {
                <Frame
                    width=COUNT_TARGET
                    height=COUNT_TARGET
                    fill={fill}
                    radius=COUNT_TARGET_RADIUS
                    focus={focused}
                    align=Align::Center
                >
                    <Frame
                        width=COUNT_SIDE
                        height=COUNT_SIDE
                        radius=COUNT_RADIUS
                        border={Border::new(ColorRole::Text).width(COUNT_OUTLINE)}
                    >
                        <Layers>
                            <Dynamic value={other} fallback=()>|count: usize| {
                                number(count, uncovered)
                            }</Dynamic>
                            <Dynamic value={count}>|count: usize| {number(count, named)}</Dynamic>
                        </Layers>
                    </Frame>
                </Frame>
            }
        }</unstyled::Button>
    }
}

#[component]
pub(crate) fn DockSwitcher(handle: DockSwitcherHandle) -> NodeId {
    let DockSwitcherHandle {
        open,
        close,
        tabs,
        fixed,
        card,
    } = handle;
    let none = create_memo(move || tabs.with(Vec::is_empty));
    let rowed = create_memo(move || fixed.with(|fixed| !fixed.is_empty()));
    view! {
        <ModalSheet open on_close={close}>
            <List spacing=Space::None>
                <Frame padding={Padding::horizontal(SHEET_PADDING)}>
                    <Text style=TextStyle::HEADING>"Open tabs"</Text>
                </Frame>
                <Frame padding=SHEET_PADDING>
                    <List spacing=CARD_SPACING>
                        <Show value={none}>
                            <EmptyState title="Nothing else is open." />
                        </Show>
                        <Grid
                            columns={vec![Track::Fraction(1.0), Track::Fraction(1.0)]}
                            column_spacing=CARD_SPACING
                            row_spacing=CARD_SPACING
                        >
                            <ForEach value={tabs}>|tab: TabId|
                                <DockSwitcherCard handle={card.call(tab)} />
                            </ForEach>
                        </Grid>
                    </List>
                </Frame>
                <Show value={rowed}>
                    <Frame padding=SHEET_PADDING>
                        <List spacing=Space::None>
                            <ForEach value={fixed}>|tab: TabId|
                                <DockSwitcherRow handle={card.call(tab)} />
                            </ForEach>
                        </List>
                    </Frame>
                </Show>
            </List>
        </ModalSheet>
    }
}

#[component]
fn DockSwitcherRow(handle: DockSwitcherCardHandle) -> NodeId {
    let DockSwitcherCardHandle {
        test_key,
        title,
        icon,
        pick,
        ..
    } = handle;
    view! {
        <ActionRow
            @test_id={format!("dock.switcher.tab.{test_key}")}
            label={title}
            glyph={icon}
            on_click={pick}
        />
    }
}

#[component]
fn DockSwitcherCard(handle: DockSwitcherCardHandle) -> NodeId {
    Place::Line.provide();
    let DockSwitcherCardHandle {
        test_key: id,
        title,
        icon,
        current,
        closable,
        menu,
        pick,
        close,
        ..
    } = handle;
    let offered = create_memo(move || menu.with(|items| !items.is_empty()));
    let close_id = format!("dock.switcher.close.{id}");
    let menu_id = format!("dock.switcher.menu.{id}");
    let outline = create_memo(move || {
        let color = match current.get() {
            true => ColorRole::Accent,
            false => ColorRole::Border,
        };
        Some(Border::new(color).width(CARD_OUTLINE))
    });
    view! {
        <Frame
            height=CARD_HEIGHT
            radius=Radius::Lg
            fill=ColorRole::Control
            border={outline}
            padding=CARD_PADDING
        >
            <List direction=Direction::Horizontal spacing=Space::None>
                <ListItem grow=1.0>
                    <Pressable
                        padding={Padding::symmetric(CARD_PADDING, CARD_PADDING_ENDS)}
                        @test_id={format!("dock.switcher.tab.{id}")}
                        label={title}
                        on_click={pick}
                    >||
                        <Frame padding={Padding::vertical(CARD_PADDING)}>
                            <List spacing=CARD_LINES>
                                <List direction=Direction::Horizontal spacing=Space::None>
                                    <Text color=TextColor::Accent align=TextAlign::Center>
                                        <Icon glyph={icon} />
                                    </Text>
                                </List>
                                <Text overflow=Overflow::Ellipsis>{title}</Text>
                            </List>
                        </Frame>
                    </Pressable>
                </ListItem>
                <List spacing=Space::None>
                    {closable.then(|| view! {
                        <Button
                            icon_only=true
                            @test_id={close_id.clone()}
                            glyph=ICON_X
                            label="Close tab"
                            on_click={close}
                        />
                    })}
                    <Show value={offered}>
                        <Button
                            icon_only=true
                            @test_id={menu_id.clone()}
                            label="More"
                            glyph=ICON_ELLIPSIS_VERTICAL
                            menu={view! {
                                <unstyled::MenuNodes nodes={menu} test_prefix={menu_id.clone()} />
                            }}
                        />
                    </Show>
                </List>
            </List>
        </Frame>
    }
}
