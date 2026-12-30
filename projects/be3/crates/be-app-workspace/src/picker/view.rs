use std::time::Duration;

use be_sdk_beui::beui::icons::{ICON_ARROW_LEFT, ICON_CHEVRON_RIGHT};
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_sdk_beui::beui::{
    BackGesture, Key, KeyAt, KeyPhase, NodeId, Overflow, TextAlign, Track, Vec2,
};
use be_sdk_beui::placer::Placer;
use be_sdk_beui::shell::Shell;
use be_sdk_beui::{
    ChildMode, ChildState, DialogAnswer, EditorExt, LiveExt, SearchResults as Found, Subregion,
    SubregionContent, block_icon_color,
};
use beui::styled::on_back;
use beui::{Align, Direction};

use super::model::{Creating, Pick, PickAction, PickError};
use super::picking::Picker;
use super::rows::{Kind, Row, RowKey, Section};

const SURFACE_SIZE: Vec2 = Vec2::new(520.0, 560.0);
const PADDING: Space = Space::Md;
const CREATION_HEIGHT: f32 = 96.0;
const CREATION_INSET: Space = Space::Sm;
/// How many kinds of block to make are beside each other.
const KINDS_ACROSS: usize = 2;
const LISTED_WITHIN: Duration = Duration::from_millis(50);

type Act = Callback<PickAction>;

#[component]
pub fn PickerView(picker: Picker) -> NodeId {
    let held = picker.held();
    let act = act_on(picker);
    let error = create_memo(move || held.get().and_then(|held| held.error));
    let failure = NodeRef::new();
    let listed = opens_listed(picker, held);
    let opened = picker.surface_open();
    let surface = create_memo(move || opened.get() && listed.get());
    if !picker.sheet {
        fit(picker, held, surface, failure);
        let placer = Placer::of(picker.editor());
        create_effect(move || placer.show_card(surface.get() || error.with(Option::is_some)));
    } else {
        // As a sheet it fits itself, and says a size only as it shows.
        let shows = create_memo(move || surface.get() || error.with(Option::is_some));
        create_effect(move || {
            if shows.get() {
                picker.editor().set_intrinsic_size(SURFACE_SIZE);
            }
        });
        // What placed it takes it away once it has answered and no sheet of it is in sight,
        // whichever comes last: a block may take longer to make than the list to slide out.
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
    let made = now();
    let real = std::time::Instant::now();
    let frames = StoredCell::new(0);
    let ticks = create_timer(move || {
        frames.set(frames.get() + 1);
        Some(now() + Duration::from_millis(1))
    });
    ticks.start(Duration::ZERO);
    let told = StoredCell::new(false);
    create_effect(move || {
        if !told.get() && held.with(|held| held.as_ref().is_some_and(|held| picker.listed(held))) {
            told.set(true);
            ticks.stop();
            eprintln!("LISTED frames={} clock={:?} real={:?} opened_before={}", frames.get(), now() - made, real.elapsed(), opens.get_untracked());
        }
    });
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

fn fit(picker: Picker, held: Memo<Option<Pick>>, surface: Memo<bool>, failure: NodeRef) {
    let shown = create_memo(move || {
        let surface = surface.get();
        held.with(|held| match held {
            Some(held) if held.error.is_some() => Fit::Node(failure),
            Some(held) if surface => Fit::Size(Vec2::new(SURFACE_SIZE.x, card_height(held))),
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

fn card_height(held: &Pick) -> f32 {
    match held.creating.is_none() {
        true => SURFACE_SIZE.y,
        false => creation_height(Some(held)) + 2.0 * CREATION_INSET.px(),
    }
}

fn act_on(picker: Picker) -> Act {
    Callback::new(move |action: PickAction| picker.act(action))
}

fn close_surface(picker: Picker) {
    let creating = untrack(|| picker.pick()).and_then(|held| held.creating);
    match creating {
        Some(Creating {
            child: Some(child), ..
        }) => Shell::of(picker.editor()).dismiss_child(child),
        Some(_) => picker.act(PickAction::CancelCreation),
        None => picker.act(PickAction::Close),
    }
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
    let failed = create_memo(move || error.with(Option::is_some));
    let leave = move || match failed.get_untracked() {
        true => act.call(PickAction::DismissError),
        false => close_surface(picker),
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
                        <PickerSurface picker held act />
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
    let creating = create_memo(move || {
        held.with(|held| held.as_ref().is_some_and(|held| held.creating.is_some()))
    });
    let room = SheetRoom::new();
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
                on_dismiss={move || close_surface(picker)}
            >||
                <Frame
                    height={move || match creating.get() {
                        true => Length::INTRINSIC,
                        false => Length::Size(Size::Custom(room.at(Detent::High.share()))),
                    }}
                >
                    <PickerSurface picker held act />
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

#[component]
fn PickerSurface(picker: Picker, held: Memo<Option<Pick>>, act: Act) -> NodeId {
    let creating = create_memo(move || {
        held.with(|held| held.as_ref().is_some_and(|it| it.creating.is_some()))
    });
    view! {
        <List spacing=Space::None>
            <Show value={creating}>
                <ListItem>
                    <CreateBody picker held />
                </ListItem>
            </Show>
            <Show value={move || !creating.get()}>
                <ListItem grow=1.0>
                    <PickerPages picker held act />
                </ListItem>
            </Show>
        </List>
    }
}

/// The page shown, which came in over the one before and goes away with back.
#[component]
fn PickerPages(picker: Picker, held: Memo<Option<Pick>>, act: Act) -> NodeId {
    let page = create_memo(move || held.with(|held| held.as_ref().map(|held| held.page.nth)));
    let under = create_memo(move || {
        held.with(|held| held.as_ref().is_some_and(|held| !held.before.is_empty()))
    });
    // The page a back gesture takes away, until another is opened.
    let leaving = create_signal(None);
    let stays = move || leaving.with(|leaving| leaving.is_none() || *leaving == page.get());
    let slide = ComponentRef::<BackSlideApi>::new();
    create_effect_on(
        move || page.get(),
        move |&page, before| {
            if before.is_some_and(|before| page > *before) {
                slide.get().arrive();
            }
        },
    );
    let acts = Callback::new(move |action: PickAction| match action {
        PickAction::Out if picker.out_is_back() => {
            slide.get().go_back();
        }
        action => act.call(action),
    });
    let field = NodeRef::new();
    let built = view! {
        <BackSlide
            enabled={move || under.get() && stays()}
            api={slide}
            behind={move || {
                let over = page.get_untracked();
                leaving.set(over);
                on_cleanup(move || leaving.set(None));
                let before = picker.before();
                view! {
                    <PickerList
                        picker={before}
                        held={before.held()}
                        field={NodeRef::new()}
                        act={move |action: PickAction| {
                            // Pressed before the page over it is gone.
                            if page.get_untracked() == over {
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
            <PickerList picker held field act={acts} />
        </BackSlide>
    };
    // Only as it opens: a folder gone into by touch would bring the keyboard up over it.
    create_effect(move || {
        if let Some(node) = field.try_get() {
            node.focus_into();
        }
    });
    built
}

/// The one field and the one list under it.
#[component]
fn PickerList(picker: Picker, held: Memo<Option<Pick>>, field: NodeRef, act: Act) -> NodeId {
    let editor = picker.editor();
    let search = create_memo(move || picker.search(held.get().as_ref()?));
    let found = create_memo(move || {
        let search = search.get()?;
        let found = editor.search(search.clone()).get();
        found.or_else(|| {
            let page = held.with(|held| held.as_ref().and_then(|held| held.page.found.clone()));
            page.filter(|(kept, _)| *kept == search)
                .map(|(_, found)| found)
        })
    });
    create_effect(move || {
        if let (Some(search), Some(found)) = (search.get(), found.get()) {
            picker.keep_found(search, found);
        }
    });
    let pending = create_memo(move || search.with(Option::is_some) && found.with(Option::is_none));
    let page = create_memo(move || held.with(|held| held.as_ref().map(|held| held.page.nth)));
    // The rows of the text before stay until what is typed is answered, those of the same page.
    let listed = create_memo(move |before: Option<&(Option<usize>, Vec<Section>)>| {
        let page = page.get();
        let sections = match (held.get(), pending.get(), before) {
            (_, true, Some((of, before))) if *of == page => before.clone(),
            (Some(held), false, _) => found.with(|found| picker.sections(&held, found.as_ref())),
            _ => Vec::new(),
        };
        (page, sections)
    });
    let sections = create_memo(move || listed.with(|(_, sections)| sections.clone()));
    // While more may be found nothing to make is among them, which Enter would make of a name
    // that is there already.
    let finding = create_memo(move || {
        found.with(|found| {
            let found = found.as_ref();
            found.is_some_and(|found| found.listing || !found.searched)
        })
    });
    let results = create_memo(move || {
        sections.with(|sections| {
            // A kind called what is typed that goes before the files is what Enter makes at once.
            let first = sections.first().map(|section| section.kind);
            let rows = sections.iter().flat_map(|section| &section.rows);
            let rows = rows.filter(|row| match row.key.0 {
                Kind::New => !finding.get(),
                Kind::Kinds => first == Some(Kind::Kinds) || !finding.get(),
                _ => true,
            });
            rows.map(|row| row.key.clone()).collect::<Vec<_>>()
        })
    });
    let kinds = create_memo(move || {
        sections.with(|sections| sections.iter().map(|it| it.kind).collect::<Vec<_>>())
    });
    let told = create_memo(move || match pending.get() {
        true => "Searching\u{2026}".to_owned(),
        false => found.with(|found| found.as_ref().map(told).unwrap_or_default()),
    });
    let count = create_memo(move || {
        sections.with(|sections| {
            let found = sections.iter().filter(|it| !it.kind.makes());
            let rows = found.flat_map(|section| &section.rows);
            rows.filter(|row| !matches!(row.does, PickAction::More(_)))
                .count()
        })
    });
    let said = move || match (search.with(Option::is_some), told.with(String::is_empty)) {
        (false, _) => String::new(),
        (true, false) => told.get(),
        (true, true) => match count.get() {
            1 => "1 result".to_owned(),
            count => format!("{count} results"),
        },
    };
    let highlighted = create_signal(None);
    let choose = move |key: RowKey| {
        let does = sections.with_untracked(|sections| {
            let mut rows = sections.iter().flat_map(|section| &section.rows);
            rows.find(|row| row.key == key).map(|row| row.does.clone())
        });
        let Some(does) = does else { return };
        let before = match does {
            PickAction::More(_) => results.get_untracked(),
            _ => Vec::new(),
        };
        act.call(does.named(picker.typed()));
        if !before.is_empty() {
            // On to the first of the rows that came.
            let rows = results.get_untracked();
            highlighted.set(rows.into_iter().find(|row| !before.contains(row)));
        }
    };
    view! {
        <SearchResults
            query={picker.query}
            results
            label="Search your files"
            highlighted
            pending
            said={said}
            on_select={choose}
        >||
            <Frame padding=PADDING>
                <List spacing=Space::Sm>
                    <SearchField
                        @node_ref={&field}
                        @test_id="picker.search"
                        placeholder="Search your files"
                    />
                    <ListItem grow=1.0>
                        <Dynamic value={page}>|_: Option<usize>|
                            <Scroll>
                                <SearchResultList>
                                    <ForEach value={kinds}>|kind: Kind|
                                        <SectionRows kind sections field act />
                                    </ForEach>
                                </SearchResultList>
                            </Scroll>
                        </Dynamic>
                    </ListItem>
                    <Show value={move || !told.with(String::is_empty)}>
                        <Text style=TextStyle::CAPTION @test_id="picker.told">{told}</Text>
                    </Show>
                </List>
            </Frame>
        </SearchResults>
    }
}

/// What is still under way of a search, or that it found nothing.
fn told(found: &Found) -> String {
    let nothing = found.names.is_empty() && found.hits.is_empty();
    match (found.listing, found.searched) {
        (true, _) => "Your files are still being listed, so more may be found.",
        (false, false) => "Searching in your files\u{2026}",
        (false, true) if nothing => "No file is named so or says so.",
        (false, true) => "",
    }
    .to_owned()
}

#[component]
fn SectionRows(kind: Kind, sections: Memo<Vec<Section>>, field: NodeRef, act: Act) -> NodeId {
    let on_button = create_signal(false);
    let out = move || {
        // The button goes with its folder, so the keyboard goes back to the field.
        if on_button.get_untracked()
            && let Some(field) = field.try_get()
        {
            field.focus_into();
        }
        act.call(PickAction::Out);
    };
    let section = create_memo(move || {
        sections.with(|sections| sections.iter().find(|it| it.kind == kind).cloned())
    });
    let title = create_memo(move || section.get().map(|it| it.title).unwrap_or_default());
    let rows = create_memo(move || section.get().map(|it| it.rows).unwrap_or_default());
    let across = match kind.makes() {
        true => KINDS_ACROSS,
        false => 1,
    };
    let said = create_memo(move || {
        section
            .get()
            .and_then(|it| it.empty)
            .unwrap_or_default()
            .to_owned()
    });
    let waits =
        create_memo(move || section.with(|it| it.as_ref().is_some_and(|it| it.empty.is_none())));
    let empty = move || rows.with(Vec::is_empty) && !said.with(String::is_empty);
    view! {
        <List spacing=Space::Xs2>
            <Frame padding={Padding::ZERO.top(Space::Sm)}>
                <List direction=Direction::Horizontal align=Align::Center spacing=Space::Sm>
                    {(kind == Kind::Folder).then(|| view! {
                        <Toolbar>
                            <Button
                                icon_only=true
                                glyph=ICON_ARROW_LEFT
                                label="Out of this folder"
                                @test_id="picker.out"
                                on_focus_change={on_button}
                                on_click={out}
                            />
                        </Toolbar>
                    })}
                    <ListItem grow=1.0>
                        <Text
                            style={TextStyle::CAPTION.heading(3)}
                            overflow=Overflow::Ellipsis
                            @test_id={format!("picker.{}", kind.id())}
                        >
                            {title}
                        </Text>
                    </ListItem>
                </List>
            </Frame>
            <Grid
                columns={vec![Track::Fraction(1.0); across]}
                column_spacing=Space::Xs2
                row_spacing=Space::Xs2
            >
                <ForEach value={rows} key={|row: &Row| row.key.clone()}>|row: ReadSignal<Row>|
                    <PickerRow row />
                </ForEach>
            </Grid>
            <Show value={waits}>
                <LoadingState label="Loading what is in this folder" />
            </Show>
            <Show value={empty}>
                <Frame padding={Padding::symmetric(Space::Sm, Space::Xs)}>
                    <Text color=TextColor::Muted>{said}</Text>
                </Frame>
            </Show>
        </List>
    }
}

#[component]
fn PickerRow(row: ReadSignal<Row>) -> NodeId {
    let RowKey(kind, id) = row.with_untracked(|row| row.key.clone());
    let name = create_memo(move || row.with(|row| row.name.clone()));
    let detail = create_memo(move || row.with(|row| row.detail.clone()));
    let detailed = create_memo(move || !detail.with(String::is_empty));
    let unread = create_memo(move || row.with(|row| row.unread));
    let goes_in = create_memo(move || row.with(Row::goes_in));
    let theme = use_theme();
    let color = create_memo(move || block_icon_color(&theme, row.with(|row| row.color)));
    let spoken = create_memo(move || match detailed.get() {
        true => format!("{}, {}", name.get(), detail.get()),
        false => name.get(),
    });
    let row_id = format!("picker.{}.{id}", kind.id());
    let unread_id = format!("{row_id}.unread");
    view! {
        <SearchResult key={RowKey(kind, id)} label={spoken} @test_id={row_id}>
            <List direction=Direction::Horizontal align=Align::Center spacing=Space::Sm>
                <Text color align=TextAlign::Center>
                    <Icon glyph={move || row.with(|row| row.glyph)} />
                </Text>
                <ListItem grow=1.0>
                    <List spacing=Space::None>
                        <Text
                            weight={move || match unread.get() > 0 {
                                true => Weight::Bold,
                                false => Weight::Normal,
                            }}
                            overflow=Overflow::Ellipsis
                        >
                            {name}
                        </Text>
                        <Show value={detailed}>
                            <Text style=TextStyle::CAPTION overflow=Overflow::Ellipsis>
                                {detail}
                            </Text>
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
                <Show value={goes_in}>
                    <Text color=TextColor::Muted>
                        <Icon glyph=ICON_CHEVRON_RIGHT />
                    </Text>
                </Show>
            </List>
        </SearchResult>
    }
}

#[component]
fn CreationChild(picker: Picker, held: Memo<Option<Pick>>) -> NodeId {
    let placed = create_memo(move || {
        held.with(|held| {
            held.as_ref()
                .and_then(|held| held.creating.as_ref())
                .filter(|creating| !creating.template.dialog)
                .map(creation_content)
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

fn creation_content(creating: &Creating) -> SubregionContent {
    SubregionContent::Creation {
        editor: creating.template.editor,
        template: creating.template.template.clone(),
    }
}

#[component]
fn CreateBody(picker: Picker, held: Memo<Option<Pick>>) -> NodeId {
    let creating =
        create_memo(move || held.with(|held| held.as_ref().and_then(|held| held.creating.clone())));
    let height =
        create_memo(move || Length::Size(Size::Custom(creation_height(held.get().as_ref()))));
    let placed = create_memo(move || {
        creating.with(|creating| {
            creating
                .as_ref()
                .filter(|creating| creating.template.dialog)
                .map(creation_content)
        })
    });
    let editor = picker.editor();
    view! {
        <Frame padding=CREATION_INSET>
            <Frame height=height>
                <Subregion
                    editor={editor}
                    placed={placed}
                    mode=ChildMode::Live
                    dialog=true
                    @test_id={"picker.creation"}
                    on_state={move |next: ChildState| picker.creation_state(&next)}
                />
            </Frame>
        </Frame>
    }
}

fn creation_height(held: Option<&Pick>) -> f32 {
    held.and_then(|held| held.creating.as_ref())
        .and_then(|creating| creating.height)
        .unwrap_or(CREATION_HEIGHT)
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
