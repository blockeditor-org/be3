use beui_components_styled::border::Separator;
use beui_components_styled::button::slab_row;
use beui_components_styled::focus_ring::FocusRing;
use beui_components_styled::frame::{Border, ColorRole, Frame, Radius};
use beui_components_styled::material::{Material, Pane, provide_over_page};
use beui_components_styled::place::Place;
use beui_view::types::{AboveEmbeds, DragGesture, InsetSides, Overflow, Sides, Vec2, vec2};

use crate::styled::{DockMenu, PLATE_REACH, back_label, is_location};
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
use beui_dock::{DockPathPlace, Entry, TabId};
use beui_view::primitives::{self, Interactive, Layers};
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::Align2;
use beui_view::types::Track;
use beui_view::types::icons::{
    Glyph, ICON_ARROW_LEFT, ICON_CHEVRON_DOWN, ICON_ELLIPSIS_VERTICAL, ICON_FILE_PLUS_CORNER,
    ICON_X,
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
const BAR: Place = Place::PageTitle;
const TITLE_PADDING: Space = Space::Md;
/// The same where the title is at one of the bar's round ends.
const TITLE_AT_END: Space = Space::Xl;
const TITLE_SPACING: Space = Space::Md;
const TITLE_ARROW_SPACING: Space = Space::Xs;
const SHEET_PADDING: Space = Space::Lg;
/// How far a title goes with its page as another takes its place.
const TITLE_NUDGE: Space = Space::Xl2;
const MARKS: usize = 9;
/// A mark, and the longer one over it that says which is shown, which reaches as far past it as
/// `MARK_ENDS`.
const MARK: Space = Space::Xs;
const MARK_SHOWN: Space = Space::Lg;
const MARK_ENDS: Space = Space::Xs;
const MARK_SPACING: Space = Space::Md;
/// How far the marks are from the bar's edge.
const MARKS_CLEAR: Space = Space::Xs;
const CARD_SPACING: Space = Space::Md;
const CARD_HEIGHT: Size = Size::Custom(96.0);
const CARD_PADDING: Space = Space::Sm;
const CARD_PADDING_ENDS: Space = Space::Xs;
const CARD_OUTLINE: Stroke = Stroke::Focus;
const CARD_LINES: Space = Space::Sm;

#[component]
pub(crate) fn DockStackBar(handle: DockStackHandle) -> NodeId {
    provide_on_glass(|| true);
    provide_over_page(|| true);
    BAR.provide();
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
    let lined = use_theme().lined;
    // On e-paper, where nothing is half drawn, the bar is of one page and then, from the middle, of
    // the other.
    let stepped = move |there: f32| match lined.get() {
        true => f32::from(u8::from(there >= 0.5)),
        false => there,
    };
    let cover = create_memo(move || stepped(moving.get().map_or(1.0, |moving| moving.cover)));
    let offered = create_memo(move || stepped(offered.get()));
    let uncovered = create_memo(move || 1.0 - cover.get());
    let below = create_signal(None::<DockStackPage>);
    // While both pages are there, what the bar has is what it has of the one shown.
    let prefix_below = create_memo(move || named_in(test_prefix, "below")());
    // What the bar holds of the two pages goes with them all the way: it is cut where the pieces
    // beside the title end, which grow and shrink from those of one to those of the other.
    let [lefts, rights] = std::array::from_fn(|_| BarEnds {
        page: create_signal(Vec2::ZERO),
        below: create_signal(Vec2::ZERO),
    });
    let left = lefts.between(cover, uncovered);
    let right = rights.between(offered, uncovered);
    let (named, named_below) = (taking_place(cover), taking_place(uncovered));
    let same_left = lefts.alike();
    // A title goes the way the pages do, or where the piece before it is another's size, with that.
    let nudged = move |named: Memo<f32>, own: Signal<Vec2>, side: f32| {
        create_memo(move || {
            let direction = moving.get().map_or(0.0, |moving| moving.direction);
            let along = match same_left.get() {
                true => direction * side * TITLE_NUDGE.px() * (1.0 - named.get()),
                false => left.get() - own.get().x,
            };
            vec2(along, 0.0)
        })
    };
    let title = nudged(named, lefts.page, 1.0);
    let title_below = nudged(named_below, lefts.below, -1.0);
    // An arrow that both pages have stays as it is. All else fades as the titles do.
    let arrow = move |kept: f32, named: Memo<f32>| {
        create_memo(move || match same_left.get() {
            true => kept,
            false => named.get(),
        })
    };
    let back_there = BarEnd {
        size: lefts.page,
        there: arrow(1.0, named),
        moved: create_memo(move || vec2(left.get() - lefts.page.get().x, 0.0)),
        cuts: create_memo(|| true),
    };
    let back_below = BarEnd {
        size: lefts.below,
        there: arrow(0.0, named_below),
        moved: create_memo(move || vec2(left.get() - lefts.below.get().x, 0.0)),
        cuts: create_memo(move || page.back.with(Option::is_none)),
    };
    let menu_there = BarEnd {
        size: rights.page,
        there: taking_place(offered),
        moved: create_memo(move || vec2(rights.page.get().x - right.get(), 0.0)),
        cuts: create_memo(|| true),
    };
    let menu_below = BarEnd {
        size: rights.below,
        there: taking_place(uncovered),
        moved: create_memo(move || vec2(rights.below.get().x - right.get(), 0.0)),
        cuts: create_memo(move || page.menu.with(Vec::is_empty)),
    };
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
                        clip=true
                        @test_id={named_in(test_prefix, "stack")}
                    >
                        <Frame height={slab_row()}>
                                <Layers>
                                    <Dynamic value={beneath} fallback=()>|tab: TabId| {
                                        let page = beneath_page.call(tab);
                                        below.set(Some(page));
                                        on_cleanup(move || {
                                            below.set(None);
                                            for ends in [lefts, rights] {
                                                ends.below.set(Vec2::ZERO);
                                            }
                                        });
                                        view! {
                                            <Frame inert=true>
                                                <DockStackFace
                                                    test_prefix={prefix_below}
                                                    page
                                                    back
                                                    swipe
                                                    open_switcher
                                                    switching
                                                    start={back_below}
                                                    named={named_below}
                                                    nudge={title_below}
                                                    end={menu_below}
                                                />
                                            </Frame>
                                        }
                                    }</Dynamic>
                                    <DockStackFace
                                        test_prefix
                                        page
                                        back
                                        swipe
                                        open_switcher
                                        switching
                                        start={back_there}
                                        named
                                        nudge={title}
                                        end={menu_there}
                                    />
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

/// How much is drawn of something that is there as far as `shown` says and takes the place of
/// something else: in the second half, once that is gone.
fn taking_place(shown: Memo<f32>) -> Memo<f32> {
    create_memo(move || (2.0 * shown.get() - 1.0).clamp(0.0, 1.0))
}

/// How large what the bar holds at one of its ends is, of the page shown and of the one below.
#[derive(Clone, Copy)]
struct BarEnds {
    page: Signal<Vec2>,
    below: Signal<Vec2>,
}

impl BarEnds {
    /// How far from the bar's end its piece there ends, with the page shown there as far as `page`
    /// says and the one below as far as `below`.
    fn between(self, page: Memo<f32>, below: Memo<f32>) -> Memo<f32> {
        create_memo(move || {
            let [own, other] = [self.page, self.below].map(|size| size.get().x);
            // As it is where nothing changes, with no rounding.
            match own == other && page.get() + below.get() == 1.0 {
                true => own,
                false => own * page.get() + other * below.get(),
            }
        })
    }

    fn alike(self) -> Memo<bool> {
        create_memo(move || (self.page.get().x - self.below.get().x).abs() < 0.5)
    }
}

/// What the bar holds of a page at one of its ends.
#[derive(Clone, Copy)]
struct BarEnd {
    /// Told how large it is, with the line beside it.
    size: Signal<Vec2>,
    /// How much of it is there.
    there: Memo<f32>,
    /// How far it is from where it is at rest, the line beside it too.
    moved: Memo<Vec2>,
    /// Whether that line is drawn, which one of two pages does.
    cuts: Memo<bool>,
}

/// What the bar holds of one page: back, its name as far as `named`, and its menu.
#[component]
fn DockStackFace(
    test_prefix: Memo<String>,
    page: DockStackPage,
    back: Callback<()>,
    swipe: Callback<DragGesture>,
    open_switcher: Callback<()>,
    switching: ReadSignal<bool>,
    start: BarEnd,
    named: Memo<f32>,
    nudge: Memo<Vec2>,
    end: BarEnd,
) -> NodeId {
    let DockStackPage {
        title,
        back: beneath,
        menu,
        ..
    } = page;
    // How far the piece after the title reaches over where that ends, which is cut off there.
    let over = create_memo(move || (nudge.get().x - end.moved.get().x).max(0.0));
    let backward = create_memo(move || beneath.with(Option::is_some));
    view! {
        <List direction=Direction::Horizontal align=Align::Center spacing=Space::None>
            <DockStackEnd end={start} side=Align::Start holds={backward}>
                <Show value={backward}>
                    <Button
                        icon_only=true
                        @test_id={named_in(test_prefix, "back")}
                        glyph=ICON_ARROW_LEFT
                        label={back_label(beneath)}
                        on_click={back}
                    />
                </Show>
            </DockStackEnd>
            <ListItem grow=1.0>
                <Interactive
                    press_focus=false
                    on_pointer={scroll_drag(Some(Direction::Horizontal), swipe)}
                >
                    <Frame
                        opacity={named}
                        translate={nudge}
                        @test_id={named_in(test_prefix, "stack.title")}
                    >
                        <Frame
                            clip={move || over.get() > 0.0}
                            translate={move || vec2(-over.get(), 0.0)}
                        >
                            <Frame translate={move || vec2(over.get(), 0.0)}>
                                <DockTitleButton
                                    test_prefix
                                    page
                                    switching
                                    on_click={open_switcher}
                                />
                            </Frame>
                        </Frame>
                    </Frame>
                </Interactive>
            </ListItem>
            <DockStackEnd
                end
                side=Align::End
                holds={create_memo(move || menu.with(|menu| !menu.is_empty()))}
            >
                <Dynamic value={test_prefix}>|test_prefix: String|
                    <DockMenu menu tab={title} test_prefix />
                </Dynamic>
            </DockStackEnd>
        </List>
    }
}

/// What the bar holds of a page at the end on its `side`, if it `holds` anything there, and the line
/// that cuts the bar beside it.
#[component]
fn DockStackEnd(
    end: BarEnd,
    side: Align,
    holds: Memo<bool>,
    children: Children<ListItem>,
) -> NodeId {
    let BarEnd {
        size,
        there,
        moved,
        cuts,
    } = end;
    let line = view! {
        <Show value={holds}>
            <Frame opacity={move || if cuts.get() { 1.0 } else { 0.0 }}>
                <Separator direction=Direction::Vertical />
            </Frame>
        </Show>
    };
    let piece = view! {
        <Frame opacity={there}>
            <List direction=Direction::Horizontal align=Align::Center spacing=Space::None>
                {children}
            </List>
        </Frame>
    };
    let row = match side {
        Align::End => view! {
            <List direction=Direction::Horizontal align=Align::Center spacing=Space::None>
                {line}
                {piece}
            </List>
        },
        _ => view! {
            <List direction=Direction::Horizontal align=Align::Center spacing=Space::None>
                {piece}
                {line}
            </List>
        },
    };
    let held = view! {
        <Frame translate={moved}>{row}</Frame>
    };
    report_size(held, size);
    held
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
        back,
        menu,
        ..
    } = page;
    // It is the piece at an end of the bar where nothing else is.
    let padding = create_memo(move || {
        let (left, right) = (back.with(Option::is_none), menu.with(Vec::is_empty));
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
    let lined = use_theme().lined;
    let arrow = create_memo(move || match lined.get() {
        true => TextColor::Default,
        false => TextColor::Muted,
    });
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
            // The switcher covers it as it opens, so like a menu's button it looks no different then.
            let material = create_memo(move || match hovered.get() {
                true => Material::Chrome,
                false => Material::None,
            });
            view! {
                <FocusRing focused radius={BAR.ring_radius()} offset={BAR.ring_offset()}>
                    <Pane
                        material
                        hovered
                        height={target}
                        padding
                        align={Align2::new(Align::Stretch, Align::Center)}
                    >
                        <List
                            direction=Direction::Horizontal
                            align=Align::Center
                            spacing=TITLE_ARROW_SPACING
                        >
                            <ListItem shrink=1.0>
                                <DockTitle title icon noticed />
                            </ListItem>
                            <Text
                                @test_id={named_in(test_prefix, "switch.arrow")}
                                color={arrow}
                                align=TextAlign::Center
                            >
                                <Icon glyph=ICON_CHEVRON_DOWN />
                            </Text>
                        </List>
                    </Pane>
                </FocusRing>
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
        <Frame padding={Padding::ZERO.bottom(MARKS_CLEAR)}>
            <Layers>
                <Dynamic value={count(marks)} fallback=()>|count: usize|
                    <DockMarkRow test_prefix count at opacity={shown} />
                </Dynamic>
                <Dynamic value={below} fallback=()>|count: usize|
                    <DockMarkRow test_prefix count at={beneath} opacity={uncovered} />
                </Dynamic>
            </Layers>
        </Frame>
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
        places,
        go_to,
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
        <ModalSheet open on_dismiss={close}>
            <List spacing=Space::None>
                <Dynamic
                    value={move || Some(places.call(())).filter(|places| !places.is_empty())}
                    fallback=()
                >
                    |places: Vec<DockPathPlace>| <DockSwitcherPlaces places go_to />
                </Dynamic>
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

/// The places above the page shown, from the outermost.
#[component]
fn DockSwitcherPlaces(places: Vec<DockPathPlace>, go_to: Callback<usize>) -> NodeId {
    is_location();
    view! {
        <Frame padding=SHEET_PADDING>
            <List spacing=Space::None>
                <ForEach value={(0..places.len()).collect::<Vec<_>>()}>|at: usize| {
                    let DockPathPlace { title, icon } = places[at].clone();
                    view! {
                        <ActionRow
                            @test_id={format!("dock.switcher.place.{at}")}
                            label={title}
                            glyph={icon}
                            on_click={move || go_to.call(at)}
                        />
                    }
                }</ForEach>
            </List>
        </Frame>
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
    let carried = carry.as_ref().map(|carry| carry.carried());
    let fill = create_memo(
        move || match carried.is_some_and(|carried| carried.get()) {
            // It hides the cards it is carried over.
            true => ColorRole::Surface,
            false => ColorRole::Control,
        },
    );
    let card = view! {
        <Frame
            height=CARD_HEIGHT
            radius=Radius::Card
            fill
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
