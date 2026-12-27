use be_sdk_beui::beui::canvas::Interactive;
use beui::Overflow;

use be_sdk_beui::beui::dock::styled::{DockBarGrip, DockBarSurface};
use be_sdk_beui::beui::dock::{DockAlign, DockBarPlacement, DockEdge};
use be_sdk_beui::beui::dock::{DockBar, DockPane, DockSplit, DockTab, Docking, SplitSize};
use be_sdk_beui::beui::drag::Carry;
use be_sdk_beui::beui::icons::{
    ICON_ARROW_LEFT, ICON_ARROW_RIGHT, ICON_COPY_PLUS, ICON_MAXIMIZE, ICON_STICKY_NOTE_PLUS,
    ICON_UNLINK, ICON_X,
};
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_sdk_beui::beui::{Color32, Key, KeyPress, NodeId, Vec2};
use be_sdk_beui::{
    ChildBlock, ChildBlockHandle, ChildMode, ChildState, Editor, FailedChild, LoadingPane,
};
use uuid::Uuid;

use super::slides::{Notes, Slides};
use beui::{Align, Direction};

const STAGE: &str = "stage";
const TOOLBAR: &str = "toolbar";
const NOTES: &str = "notes";
const FILMSTRIP_WIDTH: f32 = 240.0;
const NOTES_HEIGHT: f32 = 160.0;
const THUMBNAIL_WIDTH: Size = Size::Custom(176.0);
const PLAYBACK_HEIGHT: Size = Size::Xl2;
const SLIDE_HEIGHT: f32 = 540.0;
const DEFAULT_RATIO: f32 = 16.0 / 9.0;
const FILL: f32 = 0.0;
const FILMSTRIP_PADDING: Space = Space::Sm;
const NOTES_PADDING: Space = Space::Sm;
const TILE_SPACING: Space = Space::Md;
const PRESENTING: Color32 = Color32::BLACK;
const PLAYBACK_SHADE: Color32 = Color32::from_rgba_unmultiplied(0, 0, 0, 180);

#[component]
pub fn PresentationView(editor: Editor) -> NodeId {
    let slides = Slides::new(editor);
    let presenting = editor.presenting();
    let chrome = editor.chrome_shown();
    let docked_stage = NodeRef::new();
    let bare_stage = NodeRef::new();

    let editing = create_memo(move || !presenting.get());
    let docked = create_memo(move || editing.get() && chrome.get());
    create_effect(move || match docked.get() {
        true => editor.content(&docked_stage),
        false => editor.content(&bare_stage),
    });
    let keys = move |press: KeyPress| presenting.get_untracked() && navigate(slides, press);
    let read_only = editor.read_only();
    let duplicable = create_memo(move || {
        docked.get() && !read_only.get() && slides.target(slides.selected().get()).is_some()
    });
    let duplicate = Action::new("presentation.duplicate", "Duplicate slide", move || {
        if let Some(id) = slides.selected().get_untracked() {
            slides.duplicate(id);
        }
    })
    .glyph(ICON_COPY_PLUS)
    .shortcut(Chord::ctrl(Key::D))
    .enabled(duplicable)
    .register();

    view! {
        <Interactive focusable=true focused={presenting} on_key={keys}>
            <Frame
                fill={move || match presenting.get() {
                    true => ColorRole::Custom(PRESENTING.into()),
                    false => ColorRole::Background,
                }}
            >
                <Show
                    value={docked}
                    fallback={move || view! {
                        <List spacing=Space::None>
                            <ListItem grow=1.0>
                                <Stage
                                    @node_ref={&bare_stage}
                                    editor={editor}
                                    slides={slides}
                                    selected={slides.selected()}
                                    mode=ChildMode::Live
                                    own_frame={editing}
                                    fit={presenting}
                                    report_size=true
                                />
                            </ListItem>
                            <Show value={presenting}>
                                <Playback editor={editor} slides={slides} />
                            </Show>
                        </List>
                    }}
                >
                    <DeckDock
                        editor={editor}
                        slides={slides}
                        duplicate={duplicate.clone()}
                        stage={docked_stage}
                        selected={slides.selected()}
                    />
                </Show>
            </Frame>
        </Interactive>
    }
}

#[component]
fn DeckDock(
    editor: Editor,
    slides: Slides,
    duplicate: Action,
    stage: NodeRef,
    selected: ReadSignal<Option<Uuid>>,
) -> NodeId {
    view! {
        <Docking>
            <DockSplit size={SplitSize::First(FILMSTRIP_WIDTH)}>
                <DockPane id="filmstrip">
                    <DockTab title="Slides" bare=true>
                        <Filmstrip editor={editor} slides={slides} duplicate={duplicate.clone()} />
                    </DockTab>
                </DockPane>
                <DockSplit direction=Direction::Vertical size={SplitSize::Second(NOTES_HEIGHT)}>
                    <DockPane stage=true>
                        <DockTab id=STAGE>
                            <Stage
                                @node_ref={&stage}
                                editor={editor}
                                slides={slides}
                                selected={selected}
                                mode=ChildMode::Live
                                own_frame=true
                                fit=false
                                report_size=false
                            />
                        </DockTab>
                    </DockPane>
                    <DockPane>
                        <DockTab id=NOTES title="Notes" bare=true>
                            <SpeakerNotes editor={editor} slides={slides} />
                        </DockTab>
                    </DockPane>
                </DockSplit>
            </DockSplit>
            <DockBar
                id=TOOLBAR
                parent=STAGE
                placement={DockBarPlacement::Beside(DockEdge::Top, DockAlign::Start)}
            >
                <Toolbar editor={editor} slides={slides} />
            </DockBar>
        </Docking>
    }
}

#[component]
pub fn PresentationPreview(editor: Editor) -> NodeId {
    let slides = Slides::new(editor);
    let first = create_memo(move || slides.keys().with(|keys| keys.first().copied()));
    view! {
        <Stage
            editor={editor}
            slides={slides}
            selected={first}
            mode=ChildMode::Preview
            own_frame=false
            fit=true
            report_size=false
        />
    }
}

fn navigate(slides: Slides, press: KeyPress) -> bool {
    if !press.pressed {
        return false;
    }
    match press.key {
        Key::ArrowLeft | Key::PageUp => slides.step(-1),
        Key::ArrowRight | Key::PageDown | Key::Space => slides.step(1),
        Key::Home => slides.go_to(0),
        Key::End => slides.go_to(usize::MAX),
        _ => return false,
    }
    true
}

#[component]
fn Stage(
    editor: Editor,
    slides: Slides,
    selected: Prop<Option<Uuid>>,
    mode: Prop<ChildMode>,
    own_frame: Prop<bool>,
    fit: Prop<bool>,
    report_size: bool,
) -> NodeId {
    let target = create_memo(move || slides.target(selected.get()));
    let empty = create_memo(move || slides.count() == 0);
    let ratio = create_signal(DEFAULT_RATIO);
    let report = move |_state: ChildState| {
        let aspect = DEFAULT_RATIO;
        if report_size {
            editor.set_intrinsic_size(Some(Vec2::new(SLIDE_HEIGHT * aspect, SLIDE_HEIGHT)));
        }
    };

    view! {
        <Frame
            aspect_ratio={move || match fit.get() {
                true => ratio.get(),
                false => FILL,
            }}
        >
            <ChildBlock
                editor={editor}
                block={target}
                mode={mode}
                own_frame={own_frame}
                on_state={report}
                @test_id={"presentation.stage"}
            >|handle: ChildBlockHandle|
                <Show
                    value={empty}
                    fallback={move || view! {
                        <SlideStatus editor state={handle.state} />
                    }}
                >
                    <EmptyState title="No slides yet" />
                </Show>
            </ChildBlock>
        </Frame>
    }
}

/// What a slide's place shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SlideShown {
    Slide,
    Loading,
    Missing,
    Failed,
}

#[component]
fn SlideStatus(editor: Editor, state: ReadSignal<ChildState>) -> NodeId {
    let shown = create_memo(move || {
        state.with(|state| match (&state.error, state.placed) {
            (Some(_), _) => SlideShown::Failed,
            (None, false) => SlideShown::Missing,
            (None, true) if state.available => SlideShown::Slide,
            (None, true) => SlideShown::Loading,
        })
    });
    view! {
        <Layers>
            <Dynamic value={shown}>|shown: SlideShown| {
                match shown {
                    SlideShown::Slide => view! {
                        <Frame />
                    },
                    SlideShown::Loading => view! {
                        <LoadingPane label="Loading this slide" />
                    },
                    SlideShown::Missing => view! {
                        <EmptyState title="This slide's block could not be found." />
                    },
                    SlideShown::Failed => view! {
                        <FailedChild editor state />
                    },
                }
            }</Dynamic>
        </Layers>
    }
}

#[component]
fn Toolbar(editor: Editor, slides: Slides) -> NodeId {
    let read_only = editor.read_only();
    let empty = create_memo(move || slides.count() == 0);
    let position = create_memo(move || {
        let count = slides.count();
        match slides.selected().get().and_then(|id| slides.index_of(id)) {
            Some(index) => format!("Slide {} of {count}", index + 1),
            None => "No slides".to_owned(),
        }
    });
    let add_button = NodeRef::new();
    let add = move || {
        let index = slides.count();
        slides.add(index, add_button);
    };
    let present = move || editor.present(true);
    view! {
        <DockBarSurface label="Slides" spacing=Space::Md @test_id={"presentation.toolbar"}>||
            <Frame @test_id={"presentation.toolbar.grip"}>
                <DockBarGrip />
            </Frame>
            <Text style=TextStyle::CAPTION @test_id={"presentation.position"}>{position}</Text>
            <Button
                @node_ref={&add_button}
                label="Add slide"
                role=ButtonRole::Primary
                disabled={read_only}
                on_click={add}
                @test_id={"presentation.add"}
            />
            <Button
                icon_only=true
                glyph=ICON_MAXIMIZE
                label="Present"
                disabled={empty}
                on_click={present}
                @test_id={"presentation.present"}
            />
        </DockBarSurface>
    }
}

#[component]
fn Playback(editor: Editor, slides: Slides) -> NodeId {
    let over = create_signal(false);
    let position = create_memo(move || {
        let count = slides.count();
        let current = slides
            .selected()
            .get()
            .and_then(|id| slides.index_of(id))
            .map_or(0, |index| index + 1);
        format!("{current} / {count}")
    });
    let at_start =
        create_memo(move || slides.selected().get().and_then(|id| slides.index_of(id)) == Some(0));
    let at_end = create_memo(move || {
        let count = slides.count();
        slides.selected().get().and_then(|id| slides.index_of(id)) == count.checked_sub(1)
    });
    let previous = move || slides.step(-1);
    let next = move || slides.step(1);
    let stop = move || editor.present(false);

    view! {
        <Frame height=PLAYBACK_HEIGHT>
            <Interactive on_hover_change={over} @test_id={"presentation.playback"}>
                <Layers>
                    <Show value={over}>
                        <Frame
                            fill={ColorRole::Custom(PLAYBACK_SHADE.into())}
                            padding={Padding::horizontal(Space::Lg)}
                        >
                            <List
                                direction=Direction::Horizontal
                                align=Align::Center
                                spacing=Space::Md
                            >
                                <Button
                                    icon_only=true
                                    glyph=ICON_ARROW_LEFT
                                    label="Previous slide"
                                    disabled={at_start}
                                    on_click={previous}
                                    @test_id={"presentation.previous"}
                                />
                                <Text
                                    color={TextColor::Custom(Color32::WHITE.into())}
                                    @test_id={"presentation.playback.position"}
                                >
                                    {position}
                                </Text>
                                <Button
                                    icon_only=true
                                    glyph=ICON_ARROW_RIGHT
                                    label="Next slide"
                                    disabled={at_end}
                                    on_click={next}
                                    @test_id={"presentation.next"}
                                />
                                <Button
                                    icon_only=true
                                    glyph=ICON_X
                                    label="Stop presenting"
                                    on_click={stop}
                                    @test_id={"presentation.stop"}
                                />
                            </List>
                        </Frame>
                    </Show>
                </Layers>
            </Interactive>
        </Frame>
    }
}

#[component]
fn SpeakerNotes(editor: Editor, slides: Slides) -> NodeId {
    let read_only = editor.read_only();
    let selected = slides.selected();
    let notes = create_memo(move || {
        selected
            .get()
            .and_then(|id| slides.slide(id))
            .map_or(Notes::Loading, |slide| slide.notes)
    });
    let target = create_memo(move || match notes.get() {
        Notes::Block(target) => Some(target),
        Notes::None | Notes::Loading | Notes::Missing => None,
    });
    let add = move || {
        if let Some(id) = selected.get_untracked() {
            slides.add_notes(id);
        }
    };
    // Notes just made ask for the keyboard as they are placed, until they have it or the slide
    // shows other notes.
    let typing_into = slides.typing_into();
    create_effect(move || {
        let shown = target.get().map(|target| target.id);
        if typing_into
            .get()
            .is_some_and(|(notes, _)| shown.is_some_and(|shown| shown != notes))
        {
            typing_into.set(None);
        }
    });
    create_effect_on_change(move || selected.get(), move |_, _| typing_into.set(None));
    // The count of notes made to type into while these are those notes: it only grows, so a
    // new note asks again, and showing other notes asks nothing.
    let keyboard = move || {
        typing_into
            .get()
            .filter(|(notes, _)| target.get().is_some_and(|target| target.id == *notes))
            .map_or(0, |(_, made)| made)
    };
    view! {
        <Frame fill=ColorRole::Surface fill_insets=true>
            <Layers>
                <List spacing=Space::None>
                    <Match value={notes}>
                        <Case is={Notes::None}>
                            <Frame padding=NOTES_PADDING>
                                <List
                                    direction=Direction::Horizontal
                                    align=Align::Center
                                    spacing=Space::Md
                                >
                                    <Text style=TextStyle::CAPTION>
                                        "This slide has no speaker notes."
                                    </Text>
                                    <Button
                                        glyph=ICON_STICKY_NOTE_PLUS
                                        label="Add notes"
                                        disabled={read_only}
                                        on_click={add}
                                        @test_id={"presentation.notes.add"}
                                    />
                                </List>
                            </Frame>
                        </Case>
                        <Case
                            when={|notes: &Notes| matches!(notes, Notes::Loading | Notes::Missing)}
                        >|notes: ReadSignal<Notes>|
                            <Frame padding=NOTES_PADDING>
                                <Text
                                    style=TextStyle::CAPTION
                                    @test_id={"presentation.notes.status"}
                                >
                                    {create_memo(move || match notes.with(|notes| matches!(notes, Notes::Loading)) {
                                        true if slides.count() == 0 => {
                                            "Each slide has notes of its own.".to_owned()
                                        }
                                        true => "Loading the notes…".to_owned(),
                                        false => "This slide's notes could not be found.".to_owned(),
                                    })}
                                </Text>
                            </Frame>
                        </Case>
                    </Match>
                </List>
                <Show value={move || target.with(Option::is_some)}>
                    <ChildBlock
                        editor={editor}
                        block={target}
                        mode=ChildMode::Live
                        own_frame=true
                        keyboard={keyboard}
                        on_focus={Callback::new(move |()| typing_into.set(None))}
                        @test_id={"presentation.notes"}
                    >|handle: ChildBlockHandle|
                        <SlideStatus editor state={handle.state} />
                    </ChildBlock>
                </Show>
            </Layers>
        </Frame>
    }
}

/// A slide carried out of the filmstrip.
#[derive(Clone, Copy)]
struct Carried(Uuid);

#[component]
fn Filmstrip(editor: Editor, slides: Slides, duplicate: Action) -> NodeId {
    let keys = slides.keys();
    let read_only = editor.read_only();
    let empty = create_memo(move || slides.count() == 0);
    let drag = move |carried: Vec<Uuid>| {
        let id = *carried.first()?;
        (!read_only.get_untracked()).then(|| {
            Carry::new(Carried(id)).preview(move || {
                view! {
                    <SlideGhost slides id />
                }
            })
        })
    };
    let drops = RowDrops::new(
        move |Carried(id): &Carried| {
            let id = *id;
            move |drop: &RowDrop<Uuid>| {
                index_at(slides, id, drop).is_some_and(|index| slides.index_of(id) != Some(index))
            }
        },
        move |Carried(id): Carried, drop| {
            if let Some(index) = index_at(slides, id, &drop) {
                slides.move_to(id, index);
            }
        },
    );
    let menu = move |id: Uuid| {
        let duplicate = duplicate.clone();
        Some(ItemMenu::new(move || {
            // The actions are the selected slide's.
            slides.select(Some(id));
            view! {
                <SlideMenu editor slides duplicate={duplicate.clone()} id />
            }
        }))
    };
    let collection = ComponentRef::<CollectionApi<Uuid>>::new();

    view! {
        <Frame fill=ColorRole::Surface fill_insets=true>
            <Container>|area: ReadSignal<Vec2>| {
                let direction = create_memo(move || {
                    let area = area.get();
                    match area.x > area.y {
                        true => Direction::Horizontal,
                        false => Direction::Vertical,
                    }
                });
                view! {
                    <List spacing=Space::None>
                        <Show value={empty}>
                            <Frame padding=FILMSTRIP_PADDING>
                                <Text style=TextStyle::CAPTION>
                                    "Add a slide to start this deck."
                                </Text>
                            </Frame>
                        </Show>
                        <ListItem grow=1.0>
                            <Scroll direction={direction} @test_id={"presentation.filmstrip"}>
                                <Frame padding=FILMSTRIP_PADDING>
                                    <Collection
                                        api={collection}
                                        label="Slides"
                                        item={move |id: Uuid| CollectionItem {
                                            label: slide_name(slides, id),
                                            ..CollectionItem::default()
                                        }}
                                        current={slides.selected()}
                                        drag={drag}
                                        drops={vec![drops.clone()]}
                                        menu={menu}
                                        on_open={move |open: CollectionOpen<Uuid>| slides.select(Some(open.key))}
                                    >||
                                        <CollectionList
                                            keys
                                            direction={direction}
                                            spacing=TILE_SPACING
                                            entry_test_id={|id: Uuid| format!("presentation.slide.{id}")}
                                        >|slide: CollectionEntryHandle<Uuid>| {
                                            create_effect(move || {
                                                area.track();
                                                if slide.current.get() {
                                                    untrack(|| collection.get().reveal(&slide.key.get()));
                                                }
                                            });
                                            view! {
                                                <SlideTile editor slides direction id={slide.key} />
                                            }
                                        }</CollectionList>
                                    </Collection>
                                </Frame>
                            </Scroll>
                        </ListItem>
                    </List>
                }
            }</Container>
        </Frame>
    }
}

fn slide_name(slides: Slides, id: Uuid) -> String {
    slides
        .slide(id)
        .map_or_else(|| "Loading\u{2026}".to_owned(), |slide| slide.name)
}

/// Where slide `id` is in the deck once it is dropped at `drop`, if it can be.
fn index_at(slides: Slides, id: Uuid, drop: &RowDrop<Uuid>) -> Option<usize> {
    let RowDrop::Among { after, .. } = drop else {
        return None;
    };
    slides.keys().with(|keys| {
        let Some(after) = after else {
            return Some(0);
        };
        let at = keys.iter().position(|key| key == after)?;
        let before = keys[..=at].iter().filter(|key| **key != id);
        Some(before.count())
    })
}

#[component]
fn SlideGhost(slides: Slides, id: Uuid) -> NodeId {
    let label = create_memo(move || {
        let number = slides.index_of(id).map_or(0, |index| index + 1);
        format!("{number}  {}", slide_name(slides, id))
    });
    view! {
        <Frame
            width=THUMBNAIL_WIDTH
            fill=ColorRole::Control
            border={Border::FOCUS}
            radius=Radius::Md
            padding=Space::Md
            @test_id="presentation.slide-ghost"
        >
            <Text style=TextStyle::CAPTION>{label}</Text>
        </Frame>
    }
}

#[component]
fn SlideMenu(editor: Editor, slides: Slides, duplicate: Action, id: Uuid) -> Children<MenuItem> {
    let read_only = editor.read_only();
    view! {
        <MenuItem action={duplicate} @test_id={format!("presentation.slide.{id}.duplicate")} />
        <MenuItem
            label="Detach slide"
            glyph=ICON_UNLINK
            disabled={read_only}
            @test_id={format!("presentation.slide.{id}.remove")}
            on_click={move || slides.remove(id)}
        />
    }
}

#[component]
fn SlideTile(editor: Editor, slides: Slides, direction: Memo<Direction>, id: Memo<Uuid>) -> NodeId {
    // Beside each other the slides are as wide as each is, and down a column as wide as it.
    let width = move || match direction.get() {
        Direction::Horizontal => Length::Size(THUMBNAIL_WIDTH),
        Direction::Vertical => Length::FILL,
    };
    let target = create_memo(move || slides.target(Some(id.get())));
    let name = create_memo(move || slide_name(slides, id.get()));
    let number = create_memo(move || {
        slides
            .index_of(id.get())
            .map_or_else(String::new, |index| (index + 1).to_string())
    });
    view! {
        <List spacing=Space::Sm>
            <Frame
                width={width}
                aspect_ratio=DEFAULT_RATIO
                fill=ColorRole::Control
                border={Border::DEFAULT}
                radius=Radius::Sm
                @test_id={move || format!("presentation.slide.{}.picture", id.get())}
            >
                <ChildBlock
                    editor={editor}
                    block={target}
                    mode=ChildMode::Preview
                >|handle: ChildBlockHandle|
                    <SlideStatus editor state={handle.state} />
                </ChildBlock>
            </Frame>
            <List direction=Direction::Horizontal align=Align::Center spacing=Space::Sm>
                <Text style=TextStyle::CAPTION>{number}</Text>
                <ListItem grow=1.0>
                    <Text overflow=Overflow::Ellipsis style=TextStyle::CAPTION>{name}</Text>
                </ListItem>
                <CollectionEntryMenuButton
                    @test_id={move || format!("presentation.slide.{}.more", id.get())}
                />
            </List>
        </List>
    }
}
