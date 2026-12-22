use be_sdk_beui::beui::icons::{
    ICON_ARROW_LEFT, ICON_BLOCKS, ICON_CHEVRON_RIGHT, ICON_FILE_UP, ICON_FOLDER, ICON_INBOX,
    ICON_LAYOUT_TEMPLATE, ICON_LINK, ICON_SEARCH,
};
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use beui::Overflow;
use beui::styled::on_back;

use be_sdk_beui::be_sdk_ui::TemplateEntry;
use be_sdk_beui::beui::{BackGesture, Key, KeyAt, KeyPhase, NodeId, TextAlign, Vec2};
use be_sdk_beui::{
    BlockParent, ChildMode, ChildState, Subregion, SubregionContent, block_icon_color, label_glyph,
};
use uuid::Uuid;

use super::model::{
    Creating, Pick, PickAction, PickError, PickTree, Stage, TreeKey, TreeRow, TypeGroup, common,
    groups, link_rows, place_rows, slides, tile_key,
};
use super::picking::Picker;
use beui::{Align, Direction};

const SURFACE_SIZE: Vec2 = Vec2::new(520.0, 560.0);
const SIDE_BLEED: Bleed = Bleed::DIALOG.top(false).bottom(false);
const HEADER_SPACING: Space = Space::Md;
const ROW_SPACING: Space = Space::Md;
const GROUP_SPACING: Space = Space::Xs;
const CREATION_HEIGHT: f32 = 96.0;
const CREATION_INSET: Space = Space::Sm;

type Act = Callback<PickAction>;

#[component]
pub fn PickerView(picker: Picker) -> NodeId {
    let held = picker.held();
    let act = act_on(picker);
    let error = create_memo(move || held.get().and_then(|held| held.error));
    let templates = held
        .get_untracked()
        .is_some_and(|held| held.filter.templates);
    let placing = held
        .get_untracked()
        .is_some_and(|held| held.place.is_some());
    let menu = NodeRef::new();
    let failure = NodeRef::new();
    let surface =
        create_memo(move || held.with(|held| held.as_ref().is_some_and(Pick::surface_open)));
    if !picker.sheet {
        fit(picker, held, menu, failure);
        let host = picker.host();
        create_effect(move || host.show_card(surface.get() || error.with(Option::is_some)));
    }
    let view = view! {
        <List spacing=Space::None>
            <PickerMenu picker held act templates placing overlay=menu />
            <CreationChild picker held />
            {match picker.sheet {
                true => view! {
                    <ListItem>
                        <PickerSheet picker held error act />
                    </ListItem>
                },
                false => view! {
                    <ListItem grow=1.0>
                        <PickerCard picker held error act failure />
                    </ListItem>
                },
            }}
        </List>
    };
    view
}

fn fit(picker: Picker, held: Memo<Option<Pick>>, menu: NodeRef, failure: NodeRef) {
    let shown = create_memo(move || {
        held.with(|held| match held {
            Some(held) if held.error.is_some() => Fit::Node(failure),
            Some(held) if held.surface_open() => {
                Fit::Size(Vec2::new(SURFACE_SIZE.x, card_height(held)))
            }
            Some(held) if held.menu_open() => Fit::Node(menu),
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
                editor.set_intrinsic_size(Some(size));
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
        }) => picker.host().dismiss_child(child),
        Some(_) => picker.act(PickAction::CancelCreation),
        None => picker.act(PickAction::Close),
    }
}

#[component]
fn PickerMenu(
    picker: Picker,
    held: Memo<Option<Pick>>,
    act: Act,
    templates: bool,
    placing: bool,
    overlay: NodeRef,
) -> NodeId {
    let open = create_memo(move || held.with(|held| held.as_ref().is_some_and(Pick::menu_open)));
    let sheet = picker.sheet;
    let items = match templates {
        true => view! {
            <SlideItems picker held act />
        },
        false => view! {
            <TypeItems picker held act placing />
        },
    };
    view! {
        <MenuPopup
            items
            open={Binding::new(open, move |open: bool| {
                if !open {
                    act.call(PickAction::Close);
                }
            })}
            sheet
            overlay
        />
    }
}

/// The picker's page or its error, in the card its host draws around it.
#[component]
fn PickerCard(
    picker: Picker,
    held: Memo<Option<Pick>>,
    error: Memo<Option<PickError>>,
    act: Act,
    failure: NodeRef,
) -> NodeId {
    let shown = create_memo(move || {
        match (
            error.with(Option::is_some),
            held.with(|held| held.as_ref().is_some_and(Pick::surface_open)),
        ) {
            (true, _) => Some(Shows::Error),
            (false, true) => Some(Shows::Surface),
            (false, false) => None,
        }
    });
    let leave = move || match shown.get_untracked() {
        Some(Shows::Error) => act.call(PickAction::DismissError),
        Some(Shows::Surface) => close_surface(picker),
        None => {}
    };
    let open = create_memo(move || shown.get().is_some());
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
            <Dynamic value={shown}>|shown: Option<Shows>| {
                match shown {
                    Some(Shows::Error) => view! {
                        <ListItem>
                            <Frame
                                @node_ref={&failure}
                                width={Size::Popover}
                                fill=ColorRole::Surface
                            >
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
                    },
                    Some(Shows::Surface) => view! {
                        <ListItem grow=1.0>
                            <Frame fill=ColorRole::Surface>
                                <PickerSurface picker />
                            </Frame>
                        </ListItem>
                    },
                    None => view! {
                        <ListItem>
                            <Frame />
                        </ListItem>
                    },
                }
            }</Dynamic>
        </List>
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Shows {
    Surface,
    Error,
}

#[component]
fn TypeItems(
    picker: Picker,
    held: Memo<Option<Pick>>,
    act: Act,
    placing: bool,
) -> Children<MenuItem> {
    let common = create_memo(move || {
        let types = picker.types();
        held.with(|held| {
            held.as_ref()
                .map(|held| common(&types, held))
                .unwrap_or_default()
        })
    });
    let templated = create_memo(move || {
        held.with(|held| {
            held.as_ref()
                .is_some_and(|held| !picker.templates_for(held.import_parent()).is_empty())
        })
    });
    view! {
        {placing.then(|| view! {
            <LocationItem picker held act />
        })}
        <ForEach
            value={common}
            key={tile_key}
        >|entry: ReadSignal<TemplateEntry>, index: ReadSignal<usize>|
            <TypeItem act entry separated={move || placing && index.get() == 0} />
        </ForEach>
        <MoreItem act label="More blocks…" />
        <Show value={templated}>
            <TemplatesItem picker held act />
        </Show>
        <LinkItem act />
        <ImportItem held act />
    }
}

#[component]
fn MoreItem(act: Act, label: &'static str) -> MenuItem {
    view! {
        <MenuItem
            label
            glyph=ICON_BLOCKS
            separated=true
            then=MenuThen::Stay
            @test_id="picker.more"
            on_click={move || act.call(PickAction::Stage(Stage::More))}
        />
    }
}

#[component]
fn SlideItems(picker: Picker, held: Memo<Option<Pick>>, act: Act) -> Children<MenuItem> {
    let slides = create_memo(move || {
        let types = picker.types();
        held.with(|held| {
            held.as_ref()
                .map(|held| slides(&types, held))
                .unwrap_or_default()
        })
    });
    let caption = held.get_untracked().map_or_else(String::new, |held| {
        format!("New {}", held.filter.name.to_lowercase())
    });
    view! {
        <MenuCaption label={caption} />
        <MenuGrid @test_id="picker.slides">
            <ForEach value={slides} key={tile_key}>|entry: ReadSignal<TemplateEntry>|
                <TypeItem act entry />
            </ForEach>
        </MenuGrid>
        <MoreItem act label="Other blocks…" />
        <LinkItem act />
    }
}

#[component]
fn TypeItem(
    act: Act,
    entry: ReadSignal<TemplateEntry>,
    #[prop(default = false)] separated: Prop<bool>,
) -> MenuItem {
    let key = entry.with_untracked(tile_key);
    let theme = use_theme();
    view! {
        <MenuItem
            label={move || entry.with(|entry| entry.name.clone())}
            glyph={move || entry.with(|entry| entry.icon)}
            glyph_color={move || {
                let color = entry.with(|entry| entry.color)?;
                Some(block_icon_color(&theme, Some(color)).resolve(&theme))
            }}
            separated
            then=MenuThen::Stay
            @test_id={format!("picker.menu.{key}")}
            on_click={move || act.call(PickAction::Make(entry.get_untracked()))}
        />
    }
}

#[component]
fn TemplatesItem(picker: Picker, held: Memo<Option<Pick>>, act: Act) -> MenuItem {
    let templates = create_memo(move || {
        held.with(|held| {
            held.as_ref()
                .map(|held| picker.templates_for(held.import_parent()))
                .unwrap_or_default()
        })
    });
    let disabled = create_memo(move || {
        held.with(|held| held.as_ref().is_some_and(|held| held.importing.is_some()))
    });
    view! {
        <MenuItem
            label="New from template"
            glyph=ICON_LAYOUT_TEMPLATE
            page=true
            disabled
            @test_id="picker.templates"
        >
            <ForEach value={templates}>|template: Uuid| {
                let label = create_memo(move || {
                    let types = picker.types();
                    picker
                        .info(template)
                        .map(|info| info.label(types.as_ref()).name)
                        .unwrap_or_else(|| "Template".to_owned())
                });
                view! {
                    <MenuItem
                        label
                        then=MenuThen::Stay
                        @test_id={format!("picker.template.{template}")}
                        on_click={move || act.call(PickAction::CopyTemplate(template))}
                    />
                }
            }</ForEach>
        </MenuItem>
    }
}

#[component]
fn LinkItem(act: Act) -> MenuItem {
    view! {
        <MenuItem
            label="Link existing…"
            glyph=ICON_LINK
            then=MenuThen::Stay
            @test_id="picker.link-existing"
            on_click={move || act.call(PickAction::Stage(Stage::Link))}
        />
    }
}

#[component]
fn ImportItem(held: Memo<Option<Pick>>, act: Act) -> MenuItem {
    let importing = create_memo(move || {
        held.with(|held| held.as_ref().is_some_and(|held| held.importing.is_some()))
    });
    view! {
        <MenuItem
            label={move || match importing.get() {
                true => "Importing…".to_owned(),
                false => "Import a file…".to_owned(),
            }}
            glyph=ICON_FILE_UP
            disabled={importing}
            then=MenuThen::Stay
            @test_id="picker.import"
            on_click={move || act.call(PickAction::Import)}
        />
    }
}

#[component]
fn LocationItem(picker: Picker, held: Memo<Option<Pick>>, act: Act) -> MenuItem {
    let place = create_memo(move || held.with(|held| held.as_ref().and_then(|held| held.place)));
    let label = move || {
        let types = picker.types();
        match place.get() {
            Some(BlockParent::Block(id)) => picker
                .info(id)
                .map(|info| info.label(types.as_ref()).name)
                .unwrap_or_else(|| "Untitled".to_owned()),
            Some(BlockParent::Unfiled) => "Unfiled".to_owned(),
            _ => "Top level".to_owned(),
        }
    };
    let glyph = move || {
        let types = picker.types();
        place
            .get()
            .and_then(BlockParent::block)
            .and_then(|id| picker.info(id))
            .and_then(|info| label_glyph(&info.label(types.as_ref())))
            .unwrap_or(match place.get() {
                Some(BlockParent::Unfiled) => ICON_INBOX,
                _ => ICON_FOLDER,
            })
            .to_owned()
    };
    let rows = create_memo(move || {
        let types = picker.types();
        held.with(|held| {
            held.as_ref()
                .map(|held| picker.tree(PickTree::Place, |graph| place_rows(&types, held, graph)))
                .unwrap_or_default()
        })
    });
    let keys = create_memo(move || {
        rows.get()
            .into_iter()
            .map(|row| row.key)
            .collect::<Vec<_>>()
    });
    view! {
        <MenuItem lead="New in" label={label} glyph={glyph} page=true @test_id="picker.location">
            <ForEach value={keys}>|key: TreeKey| {
                let row = create_memo({ let key = key.clone(); move || {
                    rows.get().into_iter().find(|row| row.key == key)
                } });
                view! {
                    <PlaceItem act place key row />
                }
            }</ForEach>
        </MenuItem>
    }
}

#[component]
fn PlaceItem(
    act: Act,
    place: Memo<Option<BlockParent>>,
    key: TreeKey,
    row: Memo<Option<TreeRow>>,
) -> MenuItem {
    let id = key.id();
    let unfolded = key.clone();
    let expanded = Binding::new(
        Prop::dynamic(move || {
            row.get()
                .filter(|row| row.expandable)
                .map(|row| row.expanded)
        }),
        move |open: Option<bool>| {
            act.call(PickAction::UnfoldPlace(
                unfolded.clone(),
                open == Some(true),
            ))
        },
    );
    let named = id.map_or_else(String::new, |id| format!("picker.place.{id}"));
    view! {
        <MenuItem
            label={move || row.get().map(|row| row.name).unwrap_or_default()}
            glyph={move || row.get().and_then(|row| row.icon)}
            depth={move || row.get().map(|row| row.depth)}
            expanded
            checked={move || Some(id.is_some() && place.get().and_then(BlockParent::block) == id)}
            then=MenuThen::Back
            @test_id={named}
            on_click={move || {
                if let Some(id) = id {
                    act.call(PickAction::Place(BlockParent::Block(id)));
                }
            }}
        />
    }
}

/// The picker's page on a phone, a sheet over the whole of its frame however wide that is, and its
/// error in a dialog.
#[component]
fn PickerSheet(
    picker: Picker,
    held: Memo<Option<Pick>>,
    error: Memo<Option<PickError>>,
    act: Act,
) -> NodeId {
    let open = create_memo(move || held.with(|held| held.as_ref().is_some_and(Pick::surface_open)));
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
                open
                rest=1.0
                stops={vec![1.0]}
                room
                on_close={move || close_surface(picker)}
            >||
                <Frame
                    height={move || match creating.get() {
                        true => Length::INTRINSIC,
                        false => Length::Size(Size::Custom(room.at(SHEET_STOPS[2]))),
                    }}
                >
                    <PickerSurface picker />
                </Frame>
            </ModalSheet>
            <Dialog
                open={move || error.with(Option::is_some)}
                title={error_title(error)}
                width=Size::Popover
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
fn PickerSurface(picker: Picker) -> NodeId {
    let held = picker.held();
    let act = act_on(picker);
    let shown = move || {
        held.with(|held| match held.as_ref() {
            Some(held)
                if held
                    .creating
                    .as_ref()
                    .is_some_and(|creating| creating.template.dialog) =>
            {
                Some(None)
            }
            Some(held) => Some(Some(held.stage)),
            None => None,
        })
    };
    view! {
        <List spacing=Space::None>
            <Dynamic value={shown}>|shown: Option<Option<Stage>>| {
                match shown {
                    Some(None) => view! {
                        <ListItem>
                            <CreateBody picker held />
                        </ListItem>
                    },
                    Some(Some(Stage::Link)) => view! {
                        <ListItem grow=1.0>
                            <LinkBody picker held act />
                        </ListItem>
                    },
                    Some(Some(Stage::More | Stage::Menu)) | None => view! {
                        <ListItem grow=1.0>
                            <MoreBody picker held act />
                        </ListItem>
                    },
                }
            }</Dynamic>
        </List>
    }
}

fn target_name(picker: Picker, held: &Pick) -> Option<String> {
    let block = held
        .place
        .and_then(BlockParent::block)
        .or_else(|| held.parent.block())?;
    let types = picker.types();
    picker
        .info(block)
        .map(|info| info.label(types.as_ref()).name)
}

#[component]
fn SurfaceHeader(
    title: Memo<String>,
    search: Memo<String>,
    placeholder: &'static str,
    act: Act,
) -> NodeId {
    let field = NodeRef::new();
    let built = view! {
        <List spacing=HEADER_SPACING>
            <List direction=Direction::Horizontal align=Align::Center spacing=HEADER_SPACING>
                <Button
                    icon_only=true
                    @test_id={"picker.back"}
                    glyph=ICON_ARROW_LEFT
                    label="Back to the menu"
                    variant=ButtonVariant::Ghost
                    on_click={move || act.call(PickAction::Stage(Stage::Menu))}
                />
                <ListItem grow=1.0>
                    <Text style=TextStyle::TITLE>{title}</Text>
                </ListItem>
            </List>
            <TextInput
                @node_ref={&field}
                value={Binding::new(search, move |value: String| act.call(PickAction::Search(value)))}
                placeholder
                label="Search"
                glyph=ICON_SEARCH
                @test_id={"picker.search"}
            />
        </List>
    };
    if let Some(node) = field.try_get() {
        node.focus_into();
    }
    built
}

fn search_of(held: Memo<Option<Pick>>) -> Memo<String> {
    create_memo(move || {
        held.with(|held| {
            held.as_ref()
                .map(|held| held.search.clone())
                .unwrap_or_default()
        })
    })
}

#[component]
fn MoreBody(picker: Picker, held: Memo<Option<Pick>>, act: Act) -> NodeId {
    let title = create_memo(move || {
        held.with(|held| held.as_ref().and_then(|held| target_name(picker, held)))
            .map_or_else(
                || "Add a block".to_owned(),
                |name| format!("Add a block to {name}"),
            )
    });
    let groups = create_memo(move || {
        let types = picker.types();
        held.with(|held| {
            held.as_ref()
                .map(|held| groups(&types, held))
                .unwrap_or_default()
        })
    });
    view! {
        <DialogBody
            id="picker"
            scrolls=false
            actions={vec![DialogAction::cancel("Cancel")]}
            on_dismiss={move || act.call(PickAction::Close)}
        >
            <SurfaceHeader title search={search_of(held)} placeholder="Search block types" act />
            <ListItem grow=1.0>
                <Scroll bleed=SIDE_BLEED>
                    <List spacing=ROW_SPACING>
                        <ForEach
                            value={groups}
                            key={|group: &TypeGroup| group.title.clone()}
                            fallback={|| view! {
                                <Text style=TextStyle::CAPTION>"No block types match."</Text>
                            }}
                        >|group: ReadSignal<TypeGroup>|
                            <TypeGroupView act group />
                        </ForEach>
                    </List>
                </Scroll>
            </ListItem>
        </DialogBody>
    }
}

#[component]
fn TypeGroupView(act: Act, group: ReadSignal<TypeGroup>) -> NodeId {
    let title = create_memo(move || group.with(|group| group.title.clone()));
    view! {
        <List spacing=GROUP_SPACING>
            <Text style=TextStyle::CAPTION>{title}</Text>
            <ForEach
                value={move || group.with(|group| group.types.clone())}
                key={tile_key}
            >|entry: ReadSignal<TemplateEntry>|
                <TypeRow act entry />
            </ForEach>
        </List>
    }
}

#[component]
fn TypeRow(act: Act, entry: ReadSignal<TemplateEntry>) -> NodeId {
    let key = entry.with_untracked(tile_key);
    let theme = use_theme();
    view! {
        <ListRow
            @test_id={format!("picker.more.{key}")}
            label={move || entry.with(|entry| entry.name.clone())}
            glyph={move || entry.with(|entry| entry.icon)}
            glyph_color={move || {
                Some(block_icon_color(&theme, entry.with(|entry| entry.color)))
            }}
            size=RowSize::Regular
            on_click={move || act.call(PickAction::Make(entry.get_untracked()))}
        />
    }
}

#[component]
fn LinkBody(picker: Picker, held: Memo<Option<Pick>>, act: Act) -> NodeId {
    let title = create_memo(move || {
        held.with(|held| held.as_ref().and_then(|held| target_name(picker, held)))
            .map_or_else(
                || "Link a block".to_owned(),
                |name| format!("Link a block into {name}"),
            )
    });
    let rows = create_memo(move || {
        let types = picker.types();
        held.with(|held| {
            held.as_ref()
                .map(|held| picker.tree(PickTree::Link, |graph| link_rows(&types, held, graph)))
                .unwrap_or_default()
        })
    });
    let keys = create_memo(move || {
        rows.get()
            .into_iter()
            .map(|row| row.key)
            .collect::<Vec<_>>()
    });
    let selected = create_memo(move || {
        let key = held.with(|held| held.as_ref().and_then(|held| held.selected.clone()))?;
        rows.with(|rows| rows.iter().find(|row| row.key == key).cloned())
    });
    let chosen = create_memo(move || selected.get().filter(|row| row.enabled));
    let unready = create_memo(move || chosen.get().is_none());
    let above = create_memo(move || selected.get().map(|row| row.above).unwrap_or_default());
    let name = create_memo(move || selected.get().map(|row| row.name).unwrap_or_default());
    let link = move |row: TreeRow| {
        if let (true, Some(id)) = (row.enabled, row.key.id()) {
            act.call(PickAction::Link(id, row.block_type));
        }
    };
    let item = move |key: TreeKey| {
        rows.with(|rows| {
            rows.iter().find(|row| row.key == key).map(|row| TreeItem {
                label: row.name.clone(),
                depth: row.depth,
                expandable: row.expandable,
                expanded: row.expanded,
            })
        })
        .unwrap_or(TreeItem {
            label: String::new(),
            depth: 0,
            expandable: false,
            expanded: false,
        })
    };
    let selected_key =
        create_memo(move || held.with(|held| held.as_ref().and_then(|held| held.selected.clone())));
    let empty_text = create_memo(move || {
        match held.with(|held| {
            held.as_ref()
                .is_none_or(|held| held.search.trim().is_empty())
        }) {
            true => "No blocks are available to link.".to_owned(),
            false => "No matching blocks.".to_owned(),
        }
    });
    view! {
        <DialogBody
            id="picker"
            scrolls=false
            actions={vec![
                DialogAction::cancel("Cancel"),
                DialogAction::primary("Link", move || {
                    if let Some(row) = chosen.get_untracked() {
                        link(row);
                    }
                })
                .disabled(unready),
            ]}
            on_dismiss={move || act.call(PickAction::Close)}
        >
            <SurfaceHeader
                title
                search={search_of(held)}
                placeholder="Search by name or UUID"
                act
            />
            <Show value={move || keys.with(Vec::is_empty)}>
                <Text style=TextStyle::CAPTION>{empty_text}</Text>
            </Show>
            <ListItem grow=1.0>
                <Tree
                    keys
                    item
                    selected={selected_key}
                    spacing=Space::Xs2
                    bleed=SIDE_BLEED
                    row_test_id={move |key: TreeKey| match key.id() {
                        Some(id) => format!("picker.link.{id}"),
                        None => "picker.link.shared".to_owned(),
                    }}
                    on_select={move |key: TreeKey| act.call(PickAction::Select(key))}
                    on_open={move |key: TreeKey| {
                        if let Some(row) = rows.with_untracked(|rows| rows.iter().find(|row| row.key == key).cloned()) {
                            link(row);
                        }
                    }}
                    on_expand={move |(key, open): (TreeKey, bool)| act.call(PickAction::Unfold(key, open))}
                >|item: beui::styled::TreeRow<TreeKey>| {
                    let key = item.key.clone();
                    let row = create_memo({ let key = key.clone(); move || rows.with(|rows| rows.iter().find(|row| row.key == key).cloned()) });
                    view! {
                        <LinkRowFace tree_key={key} row />
                    }
                }</Tree>
            </ListItem>
            <Show value={move || name.with(|name| !name.is_empty())}>
                <List direction=Direction::Horizontal align=Align::Center spacing=HEADER_SPACING>
                    <Show value={move || above.with(|above| !above.is_empty())}>
                        <Text size=TextSize::Sm color=TextColor::Muted overflow=Overflow::Ellipsis>
                            {above}
                        </Text>
                        <Text size=TextSize::Sm color=TextColor::Muted>
                            <Icon glyph=ICON_CHEVRON_RIGHT />
                        </Text>
                    </Show>
                    <Text size=TextSize::Sm overflow=Overflow::Ellipsis>{name}</Text>
                </List>
            </Show>
        </DialogBody>
    }
}

#[component]
fn LinkRowFace(tree_key: TreeKey, row: Memo<Option<TreeRow>>) -> NodeId {
    let label = create_memo(move || row.get().map(|row| row.name).unwrap_or_default());
    let detail = create_memo(move || row.get().map(|row| row.detail).unwrap_or_default());
    let unread = create_memo(move || row.with(|row| row.as_ref().map_or(0, |row| row.unread)));
    let unread_test_id = tree_key
        .id()
        .map_or_else(String::new, |id| format!("picker.{id}.unread"));
    view! {
        <List direction=Direction::Horizontal align=Align::Center spacing=Space::Sm>
            <Text color=TextColor::Muted size=TextSize::Sm align=TextAlign::Center>
                <Icon glyph={move || row.get().and_then(|row| row.icon)} />
            </Text>
            <ListItem grow=1.0>
                <Text
                    color={move || match row.get().is_some_and(|row| row.enabled || row.section) {
                        true => TextColor::Default,
                        false => TextColor::Muted,
                    }}
                    weight={move || match row.get().is_some_and(|row| row.section || row.unread > 0) {
                        true => Weight::Bold,
                        false => Weight::Normal,
                    }}
                    overflow=Overflow::Ellipsis
                >
                    {label}
                </Text>
            </ListItem>
            <Text size=TextSize::Sm color=TextColor::Muted>{detail}</Text>
            <Show value={move || unread.get() > 0}>
                <Tooltip
                    label={move || format!("{} unread", unread.get())}
                    @test_id={unread_test_id.clone()}
                >
                    <CountBadge count={unread} />
                </Tooltip>
            </Show>
        </List>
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
