use std::ops::Range;

use beui_components_styled::border::Separator;
use beui_components_styled::button::slab_row;
use beui_components_styled::frame::{Border, ColorRole, Frame, Radius};
use beui_components_styled::material::{BarCorners, Material, Pane, provide_over_page};
use beui_components_styled::place::Place;
use beui_view::types::{AboveEmbeds, DragGesture, InsetSides, Overflow, Sides, Vec2, vec2};

use crate::styled::{DockMenu, PLATE_REACH};
use crate::unstyled::{
    DockCarriedCard, DockCoverHandle, DockMarks, DockStackHandle, DockStackPage,
    DockSwitcherCardHandle, DockSwitcherHandle,
};
use beui_components_styled::action_row::ActionRow;
use beui_components_styled::button::Button;
use beui_components_styled::empty_state::{EmptyState, LoadingLate};
use beui_components_styled::pressable::Pressable;
use beui_components_styled::sheet::ModalSheet;
use beui_components_styled::text::{Icon, Text, TextColor, TextStyle, provide_on_glass};
use beui_components_styled::theme::use_theme;
use beui_components_styled::tokens::{CornerSet, Padding, Size, Space, Stroke};
use beui_components_styled::{Grid, List};
use beui_components_unstyled as unstyled;
use beui_components_unstyled::gestures::scroll_drag;
use beui_dock::{Entry, TabId};
use beui_view::primitives::{self, Interactive, Layers};
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::Align2;
use beui_view::types::Track;
use beui_view::types::icons::{
    Glyph, ICON_ARROW_LEFT, ICON_ELLIPSIS_VERTICAL, ICON_FILE_PLUS_CORNER, ICON_X,
};
use beui_view::types::{Align, Direction, TextAlign};

/// What the bar leaves around it, over the page.
const BAR_MARGIN: Space = Space::Md;
/// How far below it a page begins at rest.
const BAR_CLEAR: Space = Space::Xs;
/// How far behind the bar the page is whole, where only the bar's round ends show it: from there it
/// fades out to the window's edge, so that what a phone shows there (its clock) is read over it.
const FADE_BEHIND: Space = Space::Md;
/// How much of it is hidden there, but on e-paper, where nothing is half hidden.
const VEIL: f32 = 0.7;
const TITLE_PADDING: Space = Space::Md;
/// The same where the title is at one of the bar's round ends.
const TITLE_AT_END: Space = Space::Xl;
/// How much of a button is there, as pages change, when the line beside it is.
const SEAM_FROM: f32 = 0.5;
const TITLE_SPACING: Space = Space::Md;
const SHEET_PADDING: Space = Space::Lg;
/// How much of the page a move leaves is covered as one title takes the other's place, and how far
/// each goes with its page meanwhile.
const TITLES_CROSS: Range<f32> = 0.4..0.6;
const TITLE_NUDGE: Space = Space::Xl3;
const MARKS: usize = 9;
/// A mark, and the longer one over it that says which is shown, which reaches as far past it as
/// `MARK_ENDS`.
const MARK: Space = Space::Xs;
const MARK_SHOWN: Space = Space::Lg;
const MARK_ENDS: Space = Space::Xs;
const MARK_SPACING: Space = Space::Md;
const CARD_SPACING: Space = Space::Md;
const CARD_HEIGHT: Size = Size::Custom(96.0);
const CARD_PADDING: Space = Space::Sm;
const CARD_PADDING_ENDS: Space = Space::Xs;
const CARD_OUTLINE: Stroke = Stroke::Focus;
const CARD_LINES: Space = Space::Sm;

#[component]
pub(crate) fn DockStackBar(handle: DockStackHandle) -> NodeId {
    provide_on_glass(|| true);
    provide_over_page();
    Place::Slab.provide();
    let DockStackHandle {
        test_prefix,
        page,
        beneath,
        beneath_page,
        moving,
        offered,
        back,
        swipe,
        open_switcher,
        switching,
    } = handle;
    let cover = create_memo(move || moving.get().map_or(1.0, |moving| moving.cover));
    let named = create_memo(move || {
        let Range { start, end } = TITLES_CROSS;
        ((cover.get() - start) / (end - start)).clamp(0.0, 1.0)
    });
    let named_below = create_memo(move || 1.0 - named.get());
    // Each title goes the way the pages do.
    let nudged = move |away: Memo<f32>, side: f32| {
        create_memo(move || {
            let direction = moving.get().map_or(0.0, |moving| moving.direction);
            vec2(direction * side * TITLE_NUDGE.px() * away.get(), 0.0)
        })
    };
    let nudge = nudged(named_below, 1.0);
    let nudge_below = nudged(named, -1.0);
    let below = create_signal(None::<DockStackPage>);
    // An arrow that both pages have stays as it is, and one that only one has goes with its title.
    let kept = create_memo(move || {
        below
            .get()
            .is_some_and(|below| page.backward.get() && below.backward.get())
    });
    let arrow = create_memo(move || match kept.get() {
        true => 1.0,
        false => named.get(),
    });
    let uncovered = create_memo(move || 1.0 - cover.get());
    let arrow_below = create_memo(move || match kept.get() {
        true => 0.0,
        false => named_below.get(),
    });
    let lined = use_theme().lined;
    let fade_length = BAR_MARGIN.px() + FADE_BEHIND.px();
    let covers = create_signal(Sides::ZERO);
    let fade = create_memo(move || match lined.get() {
        true => Sides::ZERO,
        false => Sides::ZERO.bottom(covers.get().top + fade_length),
    });
    let veil = create_memo(move || match lined.get() {
        true => 1.0,
        false => VEIL,
    });
    // Over the page lie what it fades into above the bar, where a phone's clock is too, and the bar,
    // which takes what is pressed between its buttons.
    let [over, slab] = std::array::from_fn(|_| NodeRef::new());
    let built = view! {
        <Layers>
            <List spacing=Space::None>
                <ListItem length={fade_length}>
                    <primitives::Frame takes_insets={InsetSides::ALL.bottom(false)} on_insets={covers}>
                        <Frame
                            @node_ref=&over
                            fade_edges={fade}
                            inert=true
                            @test_id={named_in(test_prefix, "stack.fade")}
                        >
                            <Frame fill=ColorRole::Background opacity={veil} />
                        </Frame>
                    </primitives::Frame>
                </ListItem>
            </List>
            <Frame padding={Padding::all(BAR_MARGIN).bottom(BAR_CLEAR)}>
                <Interactive press_focus=false>
                    <Pane
                        @node_ref=&slab
                        material=Material::Chrome
                        border={Border::new(ColorRole::Border)}
                        radius=Radius::Full
                        corners=CornerSet::ALL
                        @test_id={named_in(test_prefix, "stack")}
                    >
                        <Frame height={slab_row()}>
                                <Layers>
                                    <Dynamic value={beneath} fallback=()>|tab: TabId| {
                                        let page = beneath_page.call(tab);
                                        below.set(Some(page));
                                        on_cleanup(move || below.set(None));
                                        view! {
                                            <Frame inert=true>
                                                <DockStackFace
                                                    test_prefix
                                                    page
                                                    back
                                                    swipe
                                                    open_switcher
                                                    switching
                                                    arrow={arrow_below}
                                                    named={named_below}
                                                    nudge={nudge_below}
                                                    offered={uncovered}
                                                    cuts=false
                                                />
                                            </Frame>
                                        }
                                    }</Dynamic>
                                    <DockStackFace test_prefix page back swipe open_switcher switching arrow named nudge offered />
                                    <Frame inert=true align={Align2::new(Align::Center, Align::End)}>
                                        <DockStackMarks test_prefix marks={page.marks} below={below.read_only()} cover />
                                    </Frame>
                                </Layers>
                        </Frame>
                    </Pane>
                </Interactive>
            </Frame>
        </Layers>
    };
    for over in [over, slab] {
        above_embeds(over.get(), Some(AboveEmbeds::Paints));
    }
    built
}

/// The test id of the `part` of a bar.
fn named_in(test_prefix: Memo<String>, part: &'static str) -> impl Fn() -> String + Copy {
    move || format!("{}.{part}", test_prefix.get())
}

/// What `content` builds, in pieces of the bar, the last of them with these of its `corners`.
#[component]
fn PieceAt(corners: CornerSet, #[prop(children)] content: Build<NodeId>) -> NodeId {
    provide_context(BarCorners(Radius::Full, create_memo(move || corners)));
    content.call()
}

/// What the bar holds of one page: back as far as `arrow` says, its name as far as `named`, and its
/// menu as far as `offered`.
#[component]
fn DockStackFace(
    test_prefix: Memo<String>,
    page: DockStackPage,
    back: Callback<()>,
    swipe: Callback<DragGesture>,
    open_switcher: Callback<()>,
    switching: ReadSignal<bool>,
    arrow: Memo<f32>,
    named: Memo<f32>,
    nudge: Memo<Vec2>,
    offered: Memo<f32>,
    /// Whether the bar is cut into its pieces, which one page of two does.
    #[prop(default = true)]
    cuts: bool,
) -> NodeId {
    let DockStackPage {
        title,
        backward,
        menu,
        ..
    } = page;
    view! {
        <List direction=Direction::Horizontal align=Align::Center spacing=Space::None>
            <Show value={backward}>
                <Frame opacity={arrow}>
                    <PieceAt corners=CornerSet::LEFT>||
                        <Button
                            icon_only=true
                            @test_id={named_in(test_prefix, "back")}
                            glyph=ICON_ARROW_LEFT
                            label="Back"
                            on_click={back}
                        />
                    </PieceAt>
                </Frame>
            </Show>
            <Show value={move || cuts && backward.get() && arrow.get() > SEAM_FROM}>
                <Separator direction=Direction::Vertical />
            </Show>
            <ListItem grow=1.0>
                <Interactive
                    press_focus=false
                    on_pointer={scroll_drag(Some(Direction::Horizontal), swipe)}
                >
                    <Frame opacity={named} translate={nudge}>
                        <DockTitleButton test_prefix page switching on_click={open_switcher} />
                    </Frame>
                </Interactive>
            </ListItem>
            <Show
                value={move || cuts && offered.get() > SEAM_FROM && menu.with(|menu| !menu.is_empty())}
            >
                <Separator direction=Direction::Vertical />
            </Show>
            <Frame opacity={offered}>
                <PieceAt corners=CornerSet::RIGHT>||
                    <List direction=Direction::Horizontal align=Align::Center spacing=Space::None>
                        <Dynamic value={test_prefix}>|test_prefix: String|
                            <DockMenu menu tab={title} test_prefix />
                        </Dynamic>
                    </List>
                </PieceAt>
            </Frame>
        </List>
    }
}

/// The page's name, which opens the switcher as it is pressed.
#[component]
fn DockTitleButton(
    test_prefix: Memo<String>,
    page: DockStackPage,
    switching: ReadSignal<bool>,
    on_click: Callback<()>,
) -> NodeId {
    let DockStackPage {
        title,
        notice,
        icon,
        marks,
        backward,
        menu,
        ..
    } = page;
    // It is the piece at an end of the bar where nothing else is.
    let ends = create_memo(move || (!backward.get(), menu.with(Vec::is_empty)));
    let corners = create_memo(move || {
        let (left, right) = ends.get();
        CornerSet::new(left, right, right, left)
    });
    let padding = create_memo(move || {
        let (left, right) = ends.get();
        let side = |at_end: bool| if at_end { TITLE_AT_END } else { TITLE_PADDING };
        Padding::new(side(left), Space::None, side(right), Space::None)
    });
    let which = create_memo(move || {
        let which = |marks: DockMarks| format!("Document {} of {}", marks.at + 1, marks.count);
        marks.get().map(which).unwrap_or_default()
    });
    let noticed = create_memo(move || notice.with(Option::is_some));
    let title = create_memo(move || notice.get().unwrap_or_else(|| title.get()));
    // As high as any button beside it, so that the bar stays as it is when the page brings them.
    let target = slab_row();
    view! {
        <unstyled::Button
            @test_id={named_in(test_prefix, "switch")}
            label={title}
            description={which}
            expanded={switching}
            press_focus=false
            on_click={on_click}
        >|handle: unstyled::ButtonHandle| {
            let unstyled::ButtonHandle { hovered, focused, .. } = handle;
            let material = create_memo(move || match (switching.get(), hovered.get()) {
                (true, _) => Material::Active,
                (false, true) => Material::Chrome,
                (false, false) => Material::None,
            });
            view! {
                <Pane
                    material
                    hovered
                    focus={focused}
                    radius=Radius::Full
                    corners
                    height={target}
                    padding
                    align={Align2::new(Align::Stretch, Align::Center)}
                >
                    <DockTitle title icon noticed />
                </Pane>
            }
        }</unstyled::Button>
    }
}

#[component]
fn DockTitle(title: Memo<String>, icon: Memo<Option<Glyph>>, noticed: Memo<bool>) -> NodeId {
    let label = create_memo(move || match noticed.get() {
        true => TextColor::Accent,
        false => TextColor::Default,
    });
    view! {
        <List direction=Direction::Horizontal align=Align::Center spacing=TITLE_SPACING>
            <Show value={move || icon.with(Option::is_some)}>
                <Text color={label} align=TextAlign::Center>
                    <Icon glyph={icon} />
                </Text>
            </Show>
            <ListItem shrink=1.0>
                <Text color={label} overflow=Overflow::Ellipsis>{title}</Text>
            </ListItem>
        </List>
    }
}

/// Which of its tab's documents the page shown is, and how far a move has come to another of them.
/// Those of two tabs fade into each other.
#[component]
fn DockStackMarks(
    test_prefix: Memo<String>,
    marks: Memo<Option<DockMarks>>,
    below: ReadSignal<Option<DockStackPage>>,
    cover: Memo<f32>,
) -> NodeId {
    let other = create_memo(move || below.get().and_then(|below| below.marks.get()));
    let together = create_memo(move || {
        let same = |of: DockMarks| (of.tab, of.count);
        marks
            .get()
            .zip(other.get())
            .is_some_and(|(marks, other)| same(marks) == same(other))
    });
    let at = create_memo(move || {
        let at = marks.get().map_or(0.0, |marks| marks.at as f32);
        match other.get().filter(|_| together.get()) {
            Some(other) => at * cover.get() + other.at as f32 * (1.0 - cover.get()),
            None => at,
        }
    });
    let beneath = create_memo(move || other.get().map_or(0.0, |other| other.at as f32));
    let count = move |marks: Memo<Option<DockMarks>>| {
        create_memo(move || marks.get().map(|marks| marks.count))
    };
    let below = create_memo(move || count(other).get().filter(|_| !together.get()));
    let shown = create_memo(move || match together.get() {
        true => 1.0,
        false => cover.get(),
    });
    let uncovered = create_memo(move || 1.0 - cover.get());
    view! {
        <Layers>
            <Dynamic value={count(marks)} fallback=()>|count: usize|
                <DockMarkRow test_prefix count at opacity={shown} />
            </Dynamic>
            <Dynamic value={below} fallback=()>|count: usize|
                <DockMarkRow test_prefix count at={beneath} opacity={uncovered} />
            </Dynamic>
        </Layers>
    }
}

/// A mark for each of `count` documents, at most `MARKS` of them about the one it is `at`, with a
/// longer one over that. The marks of more move along under it as it goes among the middle ones.
#[component]
fn DockMarkRow(
    test_prefix: Memo<String>,
    count: usize,
    at: Memo<f32>,
    opacity: Memo<f32>,
) -> NodeId {
    let shown = count.min(MARKS);
    let step = |marks: f32| vec2(marks * (MARK.px() + MARK_SPACING.px()), 0.0);
    let first =
        create_memo(move || (at.get() - (MARKS / 2) as f32).clamp(0.0, (count - shown) as f32));
    let over = create_memo(move || step(at.get() - first.get()));
    let gone = create_memo(move || first.get().fract());
    let left = create_memo(move || step(-gone.get()));
    let next = create_memo(move || step(shown as f32 - gone.get()));
    let mark = |length: Space, fill: ColorRole| {
        view! {
            <Frame
                width={Size::Custom(length.px())}
                height={Size::Custom(MARK.px())}
                radius=Radius::Full
                fill
            />
        }
    };
    view! {
        <Frame opacity align=Align::Center>
            <Layers>
                <Frame padding={Padding::horizontal(MARK_ENDS)}>
                    <Frame translate={left}>
                        <List
                            @test_id={named_in(test_prefix, "marks")}
                            direction=Direction::Horizontal
                            spacing=MARK_SPACING
                        >
                            <ForEach value={(0..shown).collect::<Vec<_>>()}>|index: usize|
                                <Frame
                                    opacity={move || match index {
                                        0 => 1.0 - gone.get(),
                                        _ => 1.0,
                                    }}
                                >
                                    {mark(MARK, ColorRole::TextMuted)}
                                </Frame>
                            </ForEach>
                        </List>
                    </Frame>
                </Frame>
                <Show value={move || gone.get() > 0.0}>
                    <Frame padding={Padding::horizontal(MARK_ENDS)} align=Align::Start>
                        <Frame translate={next} opacity={gone}>
                            {mark(MARK, ColorRole::TextMuted)}
                        </Frame>
                    </Frame>
                </Show>
                <Frame translate={over} align=Align::Start>
                    <Frame @test_id={named_in(test_prefix, "mark")}>
                        {mark(MARK_SHOWN, ColorRole::Text)}
                    </Frame>
                </Frame>
            </Layers>
        </Frame>
    }
}

/// What covers a page until it is whole: nothing but its name where the bar does not name it yet, or
/// that it loads once that is `late`.
#[component]
pub(crate) fn DockCover(handle: DockCoverHandle) -> NodeId {
    let moving = match &handle {
        DockCoverHandle::Beside(_) => create_memo(|| true),
        DockCoverHandle::Shown { moving, .. } => *moving,
    };
    view! {
        <Pane
            material=Material::Plate
            reach={move || match moving.get() {
                true => Sides::symmetric(0.0, PLATE_REACH),
                false => Sides::all(PLATE_REACH),
            }}
            fill_insets=true
        >
            {match handle {
                DockCoverHandle::Beside(DockStackPage { title, icon, .. }) => view! {
                    <Frame align=Align::Center padding=SHEET_PADDING @test_id={"dock.cover.title"}>
                        <DockTitle title icon noticed={create_memo(|| false)} />
                    </Frame>
                },
                DockCoverHandle::Shown { late, .. } => view! {
                    <Layers>
                        <Show value={late}>
                            <LoadingLate label="Opening" />
                        </Show>
                    </Layers>
                },
            }}
        </Pane>
    }
}

#[component]
pub(crate) fn DockSwitcher(handle: DockSwitcherHandle) -> NodeId {
    let DockSwitcherHandle {
        open,
        close,
        documents,
        adds,
        add,
        tabs,
        closed,
        fixed,
        card,
        closed_card,
    } = handle;
    let none = create_memo(move || {
        documents.with(Vec::is_empty) && tabs.with(Vec::is_empty) && closed.with(Vec::is_empty)
    });
    let rowed = create_memo(move || fixed.with(|fixed| !fixed.is_empty()));
    view! {
        <ModalSheet open on_close={close}>
            <List spacing=Space::None>
                <Show value={none}>
                    <Frame padding=SHEET_PADDING>
                        <EmptyState title="Nothing else is open." />
                    </Frame>
                </Show>
                <DockSwitcherCards title="This tab" entries={documents} card />
                <Show value={adds}>
                    <Frame padding=SHEET_PADDING>
                        <ActionRow
                            @test_id={"dock.switcher.add"}
                            label="Add to this tab"
                            glyph={Some(ICON_FILE_PLUS_CORNER)}
                            on_click={add}
                        />
                    </Frame>
                </Show>
                <DockSwitcherCards title="Other tabs" entries={tabs} card />
                <DockSwitcherCards title="Closed" entries={closed} card={closed_card} />
                <Show value={rowed}>
                    <Frame padding=SHEET_PADDING>
                        <List spacing=Space::None>
                            <ForEach value={fixed}>|entry: Entry|
                                <DockSwitcherRow handle={card.call(entry)} />
                            </ForEach>
                        </List>
                    </Frame>
                </Show>
            </List>
        </ModalSheet>
    }
}

#[component]
fn DockSwitcherCards<K>(
    title: &'static str,
    entries: Memo<Vec<K>>,
    card: Func<K, DockSwitcherCardHandle>,
) -> NodeId
where
    K: Copy + Eq + std::hash::Hash + 'static,
{
    let any = create_memo(move || entries.with(|entries| !entries.is_empty()));
    view! {
        <List spacing=Space::None>
            <Show value={any}>
                <Frame padding={Padding::horizontal(SHEET_PADDING)}>
                    <Text style=TextStyle::HEADING>{title}</Text>
                </Frame>
                <Frame padding=SHEET_PADDING>
                    <Grid
                        columns={vec![Track::Fraction(1.0), Track::Fraction(1.0)]}
                        column_spacing=CARD_SPACING
                        row_spacing=CARD_SPACING
                    >
                        <ForEach value={entries}>|entry: K|
                            <DockSwitcherCard handle={card.call(entry)} />
                        </ForEach>
                    </Grid>
                </Frame>
            </Show>
        </List>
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
        carry,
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
    let card = view! {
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
    };
    match carry {
        Some(carry) => view! {
            <DockCarriedCard carry>{card}</DockCarriedCard>
        },
        None => card,
    }
}
