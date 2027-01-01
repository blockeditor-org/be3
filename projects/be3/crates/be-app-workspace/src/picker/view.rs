use std::time::Duration;

use be_sdk_beui::beui::icons::{ICON_ARROW_LEFT, ICON_BLOCKS, ICON_TRIANGLE_ALERT, ICON_X};
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_sdk_beui::beui::{
    BackGesture, Color32, Key, KeyAt, KeyPhase, NodeId, Overflow, TextAlign, Track, Vec2,
};
use be_sdk_beui::placer::Placer;
use be_sdk_beui::toolkit::Toolkit;
use be_sdk_beui::{
    ChildMode, ChildState, DialogAnswer, EditorExt, LiveExt, PickPurpose, Search,
    SearchResults as Found, Subregion, SubregionContent, block_icon_color, keep,
};
use beui::styled::on_back;
use beui::{Align, Direction};

use uuid::Uuid;

use super::model::{Panel, Pick, PickAction, PickError};
use super::picking::Picker;
use super::places::{PLACES_SIZE, PlacesPage};
use super::rows::{Kind, LOST, MORE, Row, RowKey, Section, Words, made_here};

const MAKES_WIDTH: f32 = 400.0;
const KINDS_SIZE: Vec2 = Vec2::new(MAKES_WIDTH, 520.0);
const FINDS_SIZE: Vec2 = Vec2::new(600.0, 600.0);
const PADDING: Space = Space::Md;
/// How many tiles are beside each other.
const TILES_ACROSS: usize = 3;
const LISTED_WITHIN: Duration = Duration::from_millis(50);

pub(crate) type Act = Callback<PickAction>;

#[component]
pub fn PickerView(picker: Picker) -> NodeId {
    let held = picker.held();
    let act = act_on(picker);
    let error = create_memo(move || held.get().and_then(|held| held.error));
    let failure = NodeRef::new();
    let making = picker.making();
    let toolkit = Toolkit::of(picker.editor());
    let grace = create_timer(move || {
        picker.late();
        None
    });
    let busy = picker.busy();
    create_effect(move || {
        if busy.get() {
            grace.start(LOADING_GRACE);
        }
    });
    create_effect(move || {
        if making.get() {
            keep(toolkit.on_dismiss(move |()| act.call(PickAction::Close)));
        }
    });
    let listed = opens_listed(picker, held);
    let opened = picker.choosing();
    let surface = create_memo(move || opened.get() && listed.get());
    if !picker.sheet {
        fit(picker, held, surface, failure);
        let placer = Placer::of(picker.editor());
        create_effect(move || placer.show_card(surface.get() || error.with(Option::is_some)));
    } else {
        // As a sheet it fits itself, and says a size, whichever, only as it shows.
        let shows = create_memo(move || surface.get() || error.with(Option::is_some));
        create_effect(move || {
            if shows.get() {
                picker.editor().set_intrinsic_size(FINDS_SIZE);
            }
        });
        // What placed it takes it away once it has answered and no sheet of it is in sight,
        // whichever comes last.
        let sheeted = create_signal(false);
        create_effect(move || {
            if surface.get() {
                sheeted.set(true);
            }
        });
        on_sheet_gone(move || sheeted.set(surface.get_untracked()));
        let placer = Placer::of(picker.editor());
        create_effect(move || {
            if held.with(Option::is_none) && !sheeted.get() {
                placer.close(DialogAnswer::Dismissed);
            }
        });
    }
    let view = view! {
        <List spacing=Space::None>
            <CreationChild picker held />
            {match picker.sheet {
                true => view! {
                    <ListItem>
                        <Layers>
                            <Show value={listed}>
                                <PickerSheet picker held surface error act />
                            </Show>
                        </Layers>
                    </ListItem>
                },
                false => view! {
                    <ListItem grow=1.0>
                        <PickerCard picker held surface error act failure />
                    </ListItem>
                },
            }}
        </List>
    };
    view
}

/// Whether it opens yet: with what it lists where that is here within a frame or two, so that a person
/// sees it once, or else at once, with the room for it. A sheet is made only then: it goes on
/// from the height of the one it was asked in as it is made.
fn opens_listed(picker: Picker, held: Memo<Option<Pick>>) -> ReadSignal<bool> {
    let opens = create_signal(false);
    let waited = create_timer(move || {
        opens.set(true);
        None
    });
    waited.start(LISTED_WITHIN);
    create_effect(move || {
        if !opens.get() && held.with(|held| held.as_ref().is_some_and(|held| picker.listed(held))) {
            waited.stop();
            opens.set(true);
        }
    });
    opens.read_only()
}

/// Gives the frame the size of what is shown. What New offers never changes, so it is as high as
/// that. A list is as high as it may be, however little it opens with: the next letter may find a
/// screenful, and a frame that grew for it would move the field being typed in, as the frame stands
/// on what opened it as often as it hangs from it.
fn fit(picker: Picker, held: Memo<Option<Pick>>, surface: Memo<bool>, failure: NodeRef) {
    let shown = create_memo(move || {
        let surface = surface.get();
        held.with(|held| match held {
            Some(held) if held.error.is_some() => Fit::Node(failure),
            Some(held) if surface => match held.page.panel {
                Panel::New => Fit::Node(picker.makes),
                Panel::Kinds => Fit::Size(KINDS_SIZE),
                Panel::Places => Fit::Size(PLACES_SIZE),
                Panel::Search | Panel::Link => Fit::Size(FINDS_SIZE),
            },
            Some(_) | None => Fit::Size(Vec2::new(1.0, 1.0)),
        })
    });
    let editor = picker.editor();
    create_effect(move || {
        let shown = shown.get();
        untrack(|| match shown {
            Fit::Node(node) => editor.fit_to(Some(node)),
            Fit::Size(size) => {
                editor.fit_to(None);
                editor.set_intrinsic_size(size);
            }
        });
    });
}

#[derive(Clone, Copy, PartialEq)]
enum Fit {
    Node(NodeRef),
    Size(Vec2),
}

fn act_on(picker: Picker) -> Act {
    Callback::new(move |action: PickAction| picker.act(action))
}

/// The picker's page or its error, in the card its host draws around it.
#[component]
fn PickerCard(
    picker: Picker,
    held: Memo<Option<Pick>>,
    surface: Memo<bool>,
    error: Memo<Option<PickError>>,
    act: Act,
    failure: NodeRef,
) -> NodeId {
    Ground::Filled(ColorRole::Surface).provide();
    let failed = create_memo(move || error.with(Option::is_some));
    let leave = move || match failed.get_untracked() {
        true => act.call(PickAction::DismissError),
        false => act.call(PickAction::Close),
    };
    let open = create_memo(move || failed.get() || surface.get());
    on_back(open, move |gesture| {
        if gesture == BackGesture::Invoked {
            leave();
        }
    });
    on_key(
        KeyAt::Root,
        KeyPhase::Bubble,
        KeyReveal::Focus,
        move |event| {
            let escaped = open.get_untracked()
                && event
                    .press()
                    .is_some_and(|press| press.pressed && press.key == Key::Escape);
            if escaped {
                leave();
            }
            escaped
        },
    );
    view! {
        <List spacing=Space::None>
            <Show value={failed}>
                <ListItem>
                    <Frame @node_ref={&failure} width={Size::Popover} fill=ColorRole::Surface>
                        <DialogBody
                            kind=DialogKind::Alert
                            title={error_title(error)}
                            actions={vec![DialogAction::cancel("Dismiss")]}
                            on_dismiss={leave}
                        >
                            <ErrorMessage error />
                        </DialogBody>
                    </Frame>
                </ListItem>
            </Show>
            <Show value={surface}>
                <ListItem grow=1.0>
                    <Frame fill=ColorRole::Surface>
                        <PickerPages picker held act />
                    </Frame>
                </ListItem>
            </Show>
        </List>
    }
}

/// The picker's page on a phone, a sheet over the whole of its frame however wide that is, and its
/// error in a dialog.
#[component]
fn PickerSheet(
    picker: Picker,
    held: Memo<Option<Pick>>,
    surface: Memo<bool>,
    error: Memo<Option<PickError>>,
    act: Act,
) -> NodeId {
    let room = SheetRoom::new();
    // New is as high as what it offers.
    let makes = create_memo(move || {
        let panel = held.with(|held| held.as_ref().map(|held| held.page.panel));
        panel == Some(Panel::New)
    });
    let sheeted = create_memo(|| true);
    provide_context(DialogLayout {
        narrow: sheeted,
        sheet: sheeted,
        bottom_inset: create_memo(|| 0.0),
    });
    view! {
        <Layers>
            <ModalSheet
                open={surface}
                detent=Detent::Full
                room
                on_dismiss={move || act.call(PickAction::Close)}
            >||
                <Frame
                    height={move || match makes.get() {
                        true => Length::INTRINSIC,
                        false => Length::Size(Size::Custom(room.at(Detent::High.share()))),
                    }}
                >
                    <PickerPages picker held act />
                </Frame>
            </ModalSheet>
            <Dialog
                open={move || error.with(Option::is_some)}
                title={error_title(error)}
                kind=DialogKind::Alert
                actions={vec![DialogAction::cancel("Dismiss")]}
                on_dismiss={move || act.call(PickAction::DismissError)}
            >
                <ErrorMessage error />
            </Dialog>
        </Layers>
    }
}

/// The page shown, which came in over the one before and goes away with back.
#[component]
fn PickerPages(picker: Picker, held: Memo<Option<Pick>>, act: Act) -> NodeId {
    let page = create_memo(move || held.with(|held| held.as_ref().map(shown)));
    let nth = move || page.get().map(|(nth, _)| nth);
    let under = create_memo(move || {
        held.with(|held| held.as_ref().is_some_and(|held| !held.before.is_empty()))
    });
    // The page a back gesture takes away, until another is opened.
    let leaving = create_signal(None);
    let stays = move || leaving.with(|leaving| leaving.is_none() || *leaving == nth());
    let slide = ComponentRef::<BackSlideApi>::new();
    create_effect_on(nth, move |&page, before| {
        if before.is_some_and(|before| page > *before) {
            slide.get().arrive();
        }
    });
    let back = Callback::new(move |()| {
        slide.get().go_back();
    });
    view! {
        <BackSlide
            enabled={move || under.get() && stays()}
            api={slide}
            behind={move || {
                let over = untrack(nth);
                leaving.set(over);
                on_cleanup(move || leaving.set(None));
                let before = picker.before();
                let held = before.held();
                let page = create_memo(move || held.with(|held| held.as_ref().map(shown)));
                view! {
                    <PickerPage
                        picker={before}
                        held
                        page
                        back
                        beneath=true
                        act={move |action: PickAction| {
                            // Pressed before the page over it is gone.
                            if untrack(nth) == over {
                                act.call(PickAction::Back);
                            }
                            act.call(action);
                        }}
                    />
                }
            }}
            on_back={move || {
                if untrack(stays) {
                    act.call(PickAction::Back);
                }
            }}
        >
            <PickerPage picker held page act back beneath=false />
        </BackSlide>
    }
}

fn shown(held: &Pick) -> (usize, Panel) {
    (held.page.nth, held.page.panel)
}

#[component]
fn PickerPage(
    picker: Picker,
    held: Memo<Option<Pick>>,
    page: Memo<Option<(usize, Panel)>>,
    act: Act,
    back: Callback<()>,
    /// Whether it is the page before, coming into sight beneath the one shown.
    beneath: bool,
) -> NodeId {
    view! {
        <Dynamic value={page}>|page: Option<(usize, Panel)>| {
            let field = NodeRef::new();
            // By touch the keyboard would come up over the page: only what opens to be typed into
            // has it at once.
            let typed = page == Some((0, Panel::Search));
            let focused = !beneath && (typed || !picker.sheet);
            create_effect(move || {
                if focused && let Some(node) = field.try_get() {
                    node.focus_into();
                }
            });
            view! {
                {match page {
                    None => NodeId::from(view! {
                        <Frame />
                    }),
                    Some((nth, Panel::New)) => view! {
                        <Frame
                            @node_ref={&picker.makes}
                            width={match picker.sheet {
                                true => Length::FILL,
                                false => Length::Size(Size::Custom(MAKES_WIDTH)),
                            }}
                            padding=PADDING
                            @test_id="picker.page"
                        >
                            <NewPage picker held field act back={(nth > 0).then_some(back)} />
                        </Frame>
                    },
                    Some((_, Panel::Places)) => view! {
                        <Frame padding=PADDING @test_id="picker.page">
                            <PlacesPage picker held act />
                        </Frame>
                    },
                    Some((_, panel)) => view! {
                        <Frame padding=PADDING @test_id="picker.page">
                            <ListPage picker held panel field act back />
                        </Frame>
                    },
                }}
            }
        }</Dynamic>
    }
}

/// The page's title.
fn title(picker: Picker, held: Memo<Option<Pick>>) -> Memo<String> {
    create_memo(move || {
        let title = held.with(|held| held.as_ref().map(|held| picker.title(held)));
        title.unwrap_or_default()
    })
}

/// What the page is for, between the buttons that leave it.
#[component]
pub(crate) fn Head(title: Memo<String>, back: Option<Callback<()>>, act: Act) -> NodeId {
    view! {
        <List direction=Direction::Horizontal align=Align::Center spacing=Space::Sm>
            {back.map(|back| view! {
                <Toolbar>
                    <Button
                        icon_only=true
                        glyph=ICON_ARROW_LEFT
                        label="Back"
                        @test_id="picker.back"
                        on_click={back}
                    />
                </Toolbar>
            })}
            <ListItem grow=1.0>
                <Text
                    style={TextStyle::TITLE.heading(2)}
                    overflow=Overflow::Ellipsis
                    @test_id="picker.title"
                >
                    {title}
                </Text>
            </ListItem>
            <CloseButton act />
        </List>
    }
}

#[component]
fn CloseButton(act: Act) -> NodeId {
    view! {
        <Toolbar>
            <Button
                icon_only=true
                glyph=ICON_X
                label="Close"
                @test_id="picker.close"
                on_click={move || act.call(PickAction::Close)}
            />
        </Toolbar>
    }
}

/// Makes a block: its name, the common kinds as tiles, and the way to all of them.
#[component]
fn NewPage(
    picker: Picker,
    held: Memo<Option<Pick>>,
    field: NodeRef,
    act: Act,
    /// Where it was opened over another page.
    back: Option<Callback<()>>,
) -> NodeId {
    let title = title(picker, held);
    let rows = create_memo(move || {
        let sections = held.get().map(|held| picker.sections(&held, None));
        let sections = sections.unwrap_or_default().into_iter();
        sections
            .flat_map(|section| section.rows)
            .collect::<Vec<Row>>()
    });
    let keys = create_memo(move || {
        rows.with(|rows| rows.iter().map(|row| row.key.clone()).collect::<Vec<_>>())
    });
    let more = create_memo(move || {
        held.with(|it| it.as_ref().is_some_and(|it| picker.has_more_kinds(it)))
    });
    // Enter makes a document of the first kind.
    let first = move |_: String| {
        let makes = rows.with_untracked(|rows| {
            let mut does = rows.iter().map(|row| &row.does);
            does.find(|does| matches!(does, PickAction::Make(it) if !made_here(it)))
                .cloned()
        });
        if let Some(makes) = makes {
            act.call(makes);
        }
    };
    view! {
        <List spacing=Space::Md>
            <Head title back act />
            <TextInput
                @node_ref={&field}
                @test_id="picker.name"
                value={picker.query}
                label="Name"
                placeholder="Name (optional)"
                on_submit={first}
            />
            <ListItem shrink=1.0>
                <Scroll fit=true>
                    <List spacing=Space::Md>
                        <ActionGrid keys label="Kinds to make">||
                            <TileGrid rows>|row: ReadSignal<Row>|
                                <ActionGridRow
                                    key={row.with_untracked(|row| row.key.clone())}
                                    label={spoken(row)}
                                    @test_id={row_id(row)}
                                    on_click={move || {
                                        act.call(row.with_untracked(|row| row.does.clone()));
                                    }}
                                >
                                    <TileFace row />
                                </ActionGridRow>
                            </TileGrid>
                        </ActionGrid>
                        <Show value={more}>
                            <Frame fill=ColorRole::Control radius=Radius::Group>
                                <ActionRow
                                    label="More kinds"
                                    glyph=ICON_BLOCKS
                                    trailing=RowTrailing::Chevron
                                    @test_id="picker.every"
                                    on_click={move || {
                                        act.call(PickAction::Open(Panel::Kinds, String::new()));
                                    }}
                                />
                            </Frame>
                        </Show>
                    </List>
                </Scroll>
            </ListItem>
        </List>
    }
}

/// The one field and the one list under it.
#[component]
fn ListPage(
    picker: Picker,
    held: Memo<Option<Pick>>,
    panel: Panel,
    field: NodeRef,
    act: Act,
    back: Callback<()>,
) -> NodeId {
    let editor = picker.editor();
    let title = title(picker, held);
    let search = create_memo(move || picker.search(held.get().as_ref()?));
    // What was found for the search, or with nothing typed for the one before until then.
    let answered = create_memo(move |before: Option<&Option<(Search, Found)>>| {
        let search = search.get()?;
        if let Some(found) = editor.search(search.clone()).get() {
            return Some((search, found));
        }
        let page = held.with(|held| held.as_ref().and_then(|held| held.page.found.clone()));
        let kept = page.filter(|(kept, _)| *kept == search);
        kept.or_else(|| {
            let before = before.cloned().flatten();
            before.filter(|(before, _)| before.text.is_empty() && search.text.is_empty())
        })
    });
    create_effect(move || {
        if let Some((search, found)) = answered.get() {
            picker.keep_found(search, found);
        }
    });
    let found = create_memo(move || answered.get().map(|(_, found)| found));
    let typed = create_memo(move || picker.typed().is_some());
    let pending = create_memo(move || {
        let answered = answered.with(|it| it.as_ref().map(|(search, _)| search.clone()));
        answered != search.get()
    });
    // The rows of the text before stay until what is typed is answered.
    let sections = create_memo(
        move |before: Option<&Vec<Section>>| match (held.get(), before) {
            (_, Some(before)) if typed.get() && pending.get() => before.clone(),
            (Some(held), _) => found.with(|found| picker.sections(&held, found.as_ref())),
            _ => Vec::new(),
        },
    );
    let filters =
        create_memo(
            move |before: Option<&Vec<(Uuid, String)>>| match (held.get(), found.get()) {
                (Some(held), Some(found)) => picker.filters(&held, &found),
                _ => before.cloned().unwrap_or_default(),
            },
        );
    // While more may be found nothing to make is among them, which Enter would make of a name
    // that is there already.
    let finding = create_memo(move || {
        typed.get()
            && found.with(|found| {
                let found = found.as_ref();
                found.is_some_and(|found| found.listing || !found.searched)
            })
    });
    let puts = create_memo(move || {
        held.with(|held| {
            held.as_ref()
                .is_some_and(|it| it.filter.purpose == PickPurpose::Put)
        })
    });
    let results = create_memo(move || {
        sections.with(|sections| {
            let rows = sections.iter().flat_map(|section| &section.rows);
            // A kind called what is typed that is put before the files is what Enter makes at once.
            let first = rows.clone().next();
            let first = first.is_some_and(|row| matches!(row.does, PickAction::Make(_)));
            let held_back = finding.get() && !(puts.get() && first);
            let rows = rows.filter(|row| row.key.0 != Kind::Create || !held_back);
            rows.map(|row| row.key.clone()).collect::<Vec<_>>()
        })
    });
    let kinds = create_memo(move || {
        sections.with(|sections| sections.iter().map(|it| it.kind).collect::<Vec<_>>())
    });
    let count = create_memo(move || {
        sections.with(|sections| {
            let found = sections
                .iter()
                .filter(|it| panel == Panel::Kinds || !it.kind.makes());
            let rows = found.flat_map(|section| &section.rows);
            rows.filter(|row| row.does != PickAction::More).count()
        })
    });
    let everything = create_memo(move || {
        held.with(|held| held.as_ref().is_none_or(|it| it.page.kind.is_none()))
    });
    let told = create_memo(move || match (panel, pending.get(), typed.get()) {
        (Panel::Kinds, _, _) if count.get() == 0 => "No kind is called so.".to_owned(),
        (Panel::Kinds, _, _) => String::new(),
        (_, true, _) => "Searching\u{2026}".to_owned(),
        (_, _, true) => found.with(|found| {
            let told = |found: &Found| told(found, count.get(), picker.knows_hits(found));
            found.as_ref().map(told).unwrap_or_default()
        }),
        _ if count.get() > 0 => String::new(),
        // Beneath the kinds to make there is nothing to say.
        _ if panel == Panel::Search && everything.get() => match puts.get() {
            true => String::new(),
            false => "Type to find a file by its name or by what it says.".to_owned(),
        },
        _ if found.with(|it| it.as_ref().is_some_and(|it| it.listing)) => LISTING.to_owned(),
        _ => "Nothing here yet.".to_owned(),
    });
    let said = move || match (typed.get(), told.with(String::is_empty)) {
        (false, _) => String::new(),
        (true, false) => told.get(),
        (true, true) => match count.get() {
            1 => "1 result".to_owned(),
            count => format!("{count} results"),
        },
    };
    let highlighted = create_signal(None);
    let picked = create_memo(move || held.with(|held| held.as_ref()?.page.kind));
    // Where the row that lists more was, which the first of them takes the highlight in.
    let went_on = StoredCell::new(None);
    create_effect_on(
        move || (picked.get(), typed.get()),
        move |_, _| went_on.set(None),
    );
    create_effect(move || {
        results.with(|results| {
            let next = went_on.get().and_then(|at: usize| results.get(at));
            if let Some(next) = next.filter(|next| next.1 != MORE) {
                went_on.set(None);
                highlighted.set(Some(next.clone()));
            }
        });
    });
    let choose = move |key: RowKey| {
        let does = sections.with_untracked(|sections| {
            let mut rows = sections.iter().flat_map(|section| &section.rows);
            rows.find(|row| row.key == key).map(|row| row.does.clone())
        });
        // Of the text before, it takes the name now typed.
        let does = match does {
            Some(PickAction::Open(Panel::New, _)) => {
                let typed = untrack(|| picker.typed());
                Some(PickAction::Open(Panel::New, typed.unwrap_or_default()))
            }
            does => does,
        };
        if does == Some(PickAction::More) {
            went_on.set(results.with_untracked(|results| results.iter().position(|it| *it == key)));
        }
        if let Some(does) = does {
            act.call(does);
        }
    };
    let only = Callback::new(move |kind: Option<Uuid>| {
        act.call(PickAction::Only(kind));
        if !picker.sheet
            && let Some(field) = field.try_get()
        {
            field.focus_into();
        }
    });
    let says = match panel {
        Panel::Kinds => "Find a kind",
        _ => "Search your files",
    };
    view! {
        <SearchResults
            query={picker.query}
            results
            label={says}
            highlighted
            pending={move || typed.get() && pending.get()}
            said={said}
            on_select={choose}
        >||
            <List spacing=Space::Sm>
                {(panel != Panel::Search).then(|| view! {
                    <Head title back={Some(back)} act />
                })}
                <List direction=Direction::Horizontal align=Align::Center spacing=Space::Sm>
                    <ListItem grow=1.0>
                        <SearchField
                            @node_ref={&field}
                            @test_id="picker.search"
                            placeholder={says}
                        />
                    </ListItem>
                    <Show value={move || panel == Panel::Search && !typed.get()}>
                        <CloseButton act />
                    </Show>
                </List>
                <Show value={move || !filters.with(Vec::is_empty)}>
                    <Filters filters picked only />
                </Show>
                <ListItem grow=1.0>
                    <Dynamic value={picked}>|_: Option<Uuid>|
                        <Scroll>
                            <SearchResultList>
                                <ForEach value={kinds}>|kind: Kind|
                                    <SectionRows kind sections />
                                </ForEach>
                            </SearchResultList>
                        </Scroll>
                    </Dynamic>
                </ListItem>
                <Show value={move || !told.with(String::is_empty)}>
                    <Text style=TextStyle::CAPTION @test_id="picker.told">{told}</Text>
                </Show>
            </List>
        </SearchResults>
    }
}

/// Everything, or the blocks of one kind alone. The one picked pressed again goes back to
/// everything.
#[component]
fn Filters(
    filters: Memo<Vec<(Uuid, String)>>,
    picked: Memo<Option<Uuid>>,
    only: Callback<Option<Uuid>>,
) -> NodeId {
    view! {
        <Toolbar label="Filter by kind">
            <Scroll direction=Direction::Horizontal fit=true bar=false>
                <List direction=Direction::Horizontal spacing=Space::Xs>
                    <ToggleButton
                        label="Everything"
                        pressed={Binding::new(
                            move || picked.get().is_none(),
                            move |_: bool| only.call(None),
                        )}
                        @test_id="picker.only.everything"
                    />
                    <ForEach
                        value={filters}
                        key={|(kind, _): &(Uuid, String)| *kind}
                    >|filter: ReadSignal<(Uuid, String)>| {
                        let kind = filter.with_untracked(|(kind, _)| *kind);
                        view! {
                            <ToggleButton
                                label={move || filter.with(|(_, name)| name.clone())}
                                pressed={Binding::new(
                                    move || picked.get() == Some(kind),
                                    move |picked: bool| only.call(picked.then_some(kind)),
                                )}
                                @test_id={format!("picker.only.{kind}")}
                            />
                        }
                    }</ForEach>
                </List>
            </Scroll>
        </Toolbar>
    }
}

pub(crate) const LISTING: &str = "Your files are still being listed, so more may be found.";

const UNREAD: &str = "Not every file that says so was looked at. Type more to find one.";

/// What is still under way of a search that lists `count` files so far, or that it found nothing or
/// not everything.
fn told(found: &Found, count: usize, knows_hits: bool) -> String {
    match (found.listing, found.searched && knows_hits) {
        (true, _) => LISTING.to_owned(),
        (false, false) => "Searching in your files\u{2026}".to_owned(),
        (false, true) if found.unread => UNREAD.to_owned(),
        (false, true) if count == 0 => "No file is named so or says so.".to_owned(),
        (false, true) if found.more => format!(
            "More files are named so. Type more to find one past the first {}.",
            found.names.len()
        ),
        (false, true) => String::new(),
    }
}

#[component]
fn SectionRows(kind: Kind, sections: Memo<Vec<Section>>) -> NodeId {
    let section = create_memo(move || {
        sections.with(|sections| sections.iter().find(|it| it.kind == kind).cloned())
    });
    let title = create_memo(move || section.get().map(|it| it.title).unwrap_or_default());
    let rows = create_memo(move || section.get().map(|it| it.rows).unwrap_or_default());
    view! {
        <List spacing=Space::Xs2>
            <Show value={move || !title.with(String::is_empty)}>
                <Frame padding={Padding::ZERO.top(Space::Sm)}>
                    <Text
                        style={TextStyle::CAPTION.heading(3)}
                        overflow=Overflow::Ellipsis
                        @test_id={format!("picker.{}", kind.id())}
                    >
                        {title}
                    </Text>
                </Frame>
            </Show>
            {match kind {
                Kind::New => view! {
                    <TileGrid rows>|row: ReadSignal<Row>|
                        <Listed row>
                            <TileFace row />
                        </Listed>
                    </TileGrid>
                },
                _ => view! {
                    <List spacing=Space::Xs2>
                        <ForEach
                            value={rows}
                            key={|row: &Row| row.key.clone()}
                        >|row: ReadSignal<Row>|
                            <Listed row>
                                <PickerRow row />
                            </Listed>
                        </ForEach>
                    </List>
                },
            }}
        </List>
    }
}

/// A row the arrows walk to from the field.
#[component]
fn Listed(row: ReadSignal<Row>, children: Child) -> NodeId {
    view! {
        <SearchResult
            key={row.with_untracked(|row| row.key.clone())}
            label={spoken(row)}
            @test_id={row_id(row)}
        >
            {children}
        </SearchResult>
    }
}

#[component]
fn TileGrid(
    rows: Memo<Vec<Row>>,
    #[prop(children)] tile: RenderFn<ReadSignal<Row>, NodeId>,
) -> NodeId {
    view! {
        <Grid
            columns={vec![Track::Fraction(1.0); TILES_ACROSS]}
            column_spacing=Space::Xs2
            row_spacing=Space::Xs2
        >
            <ForEach value={rows} key={|row: &Row| row.key.clone()}>|row: ReadSignal<Row>| {
                tile.call(row)
            }</ForEach>
        </Grid>
    }
}

/// All that a row says.
fn spoken(row: ReadSignal<Row>) -> Memo<String> {
    create_memo(move || {
        row.with(|row| {
            let lost = if row.lost { LOST } else { "" };
            let mut spoken = row.name.text.clone();
            for said in [&row.place, &row.says.text, row.note, lost] {
                if !said.is_empty() {
                    spoken.push_str(", ");
                    spoken.push_str(said);
                }
            }
            spoken
        })
    })
}

fn row_id(row: ReadSignal<Row>) -> String {
    row.with_untracked(|row| {
        let RowKey(kind, id) = &row.key;
        match id.is_empty() {
            true => format!("picker.{}", kind.id()),
            false => format!("picker.{}.{id}", kind.id()),
        }
    })
}

/// Marks a kind whose blocks an update loses.
#[component]
fn LostMark(row: ReadSignal<Row>) -> DynamicSegment<ListItem> {
    view! {
        <Show value={move || row.with(|row| row.lost)}>
            <Tooltip label=LOST>
                <Text size=TextSize::Detail color=TextColor::Muted>
                    <Icon glyph=ICON_TRIANGLE_ALERT />
                </Text>
            </Tooltip>
        </Show>
    }
}

#[component]
fn TileFace(row: ReadSignal<Row>) -> NodeId {
    let name = create_memo(move || row.with(|row| row.name.text.clone()));
    view! {
        <List align=Align::Center spacing=Space::Sm>
            <IconTile
                glyph={move || row.with(|row| row.glyph)}
                color={move || {
                    row.with(|row| row.color)
                        .map(|[r, g, b]| Color32::from_rgb(r, g, b))
                }}
            />
            <List direction=Direction::Horizontal align=Align::Center spacing=Space::Xs>
                <Text size=TextSize::Detail overflow=Overflow::Ellipsis align=TextAlign::Center>
                    {name}
                </Text>
                <LostMark row />
            </List>
        </List>
    }
}

#[component]
fn PickerRow(row: ReadSignal<Row>) -> NodeId {
    let place = create_memo(move || row.with(|row| row.place.clone()));
    let note = create_memo(move || row.with(|row| row.note.to_owned()));
    let unread = create_memo(move || row.with(|row| row.unread));
    let name = create_memo(move || row.with(|row| row.name.clone()));
    let says = create_memo(move || row.with(|row| row.says.clone()));
    let theme = use_theme();
    let color = create_memo(move || block_icon_color(&theme, row.with(|row| row.color)));
    let unread_id = format!("{}.unread", row_id(row));
    view! {
        <List direction=Direction::Horizontal align=Align::Center spacing=Space::Sm>
            <Text color align=TextAlign::Center>
                <Icon glyph={move || row.with(|row| row.glyph)} />
            </Text>
            <ListItem grow=1.0>
                <List spacing=Space::None>
                    <FoundWords
                        words={name}
                        weight={move || match unread.get() > 0 {
                            true => Weight::Semibold,
                            false => Weight::Regular,
                        }}
                    />
                    <Show value={move || !place.with(String::is_empty)}>
                        <Text style=TextStyle::CAPTION overflow=Overflow::Ellipsis>{place}</Text>
                    </Show>
                    <Show value={move || says.with(|says| !says.text.is_empty())}>
                        <FoundWords words={says} style=TextStyle::CAPTION />
                    </Show>
                </List>
            </ListItem>
            <Show value={move || unread.get() > 0}>
                <Tooltip
                    label={move || format!("{} unread", unread.get())}
                    @test_id={unread_id.clone()}
                >
                    <CountBadge count={unread} />
                </Tooltip>
            </Show>
            <Show value={move || !note.with(String::is_empty)}>
                <Text style=TextStyle::CAPTION>{note}</Text>
            </Show>
            <LostMark row />
        </List>
    }
}

/// Words on one line, those looked for marked.
#[component]
fn FoundWords(
    words: Memo<Words>,
    #[prop(default = TextStyle::BODY)] style: TextStyle,
    #[prop(default = Weight::Regular)] weight: Prop<Weight>,
) -> NodeId {
    let part = move |of: fn(&str, std::ops::Range<usize>) -> &str| {
        create_memo(move || {
            words.with(|words| {
                let end = words.text.len();
                of(&words.text, words.found.clone().unwrap_or(end..end)).to_owned()
            })
        })
    };
    let before = part(|text, found| &text[..found.start]);
    let found = part(|text, found| &text[found]);
    let after = part(|text, found| &text[found.end..]);
    view! {
        <Text style weight overflow=Overflow::Ellipsis>
            {before}
            <Mark>{found}</Mark>
            {after}
        </Text>
    }
}

/// What makes the block pressed, out of sight.
#[component]
fn CreationChild(picker: Picker, held: Memo<Option<Pick>>) -> NodeId {
    let placed = create_memo(move || {
        held.with(|held| {
            held.as_ref()
                .and_then(|held| held.creating.as_ref())
                .map(|creating| SubregionContent::Creation {
                    editor: creating.template.editor,
                    template: creating.template.template.clone(),
                })
        })
    });
    let editor = picker.editor();
    view! {
        <Frame width=Size::Custom(0.0) height=Size::Custom(0.0)>
            <Frame width=Size::Custom(1.0) height=Size::Custom(1.0)>
                <Subregion
                    editor={editor}
                    placed={placed}
                    mode=ChildMode::Live
                    punch=false
                    on_state={move |state: ChildState| picker.creation_state(&state)}
                />
            </Frame>
        </Frame>
    }
}

fn error_title(error: Memo<Option<PickError>>) -> Memo<String> {
    create_memo(move || error.get().map(|error| error.title).unwrap_or_default())
}

#[component]
fn ErrorMessage(error: Memo<Option<PickError>>) -> NodeId {
    let text = create_memo(move || error.get().map(|error| error.message).unwrap_or_default());
    let failed =
        create_memo(move || error.with(|error| error.as_ref().is_some_and(|error| error.failed)));
    view! {
        <DialogMessage text={text} failed />
    }
}
