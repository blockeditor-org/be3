//! The page of a folder, or of a section of the files: where it lies and what it is, how it lists what
//! it holds, and that, flat: the files beside it are the tree.

use std::rc::Rc;

use be_sdk_beui::be_block::{self, FilesSection};
use be_sdk_beui::be_block_content::BlockContent;
use be_sdk_beui::be_sdk_ui::BlockTypes as _;
use be_sdk_beui::beui::icons::{
    Glyph, ICON_ARROW_UP_DOWN, ICON_ELLIPSIS, ICON_LAYOUT_GRID, ICON_LIST, ICON_PLUS, ICON_SEARCH,
};
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_sdk_beui::beui::{Align, Align2, Color32, Direction, Justify, NodeId, Overflow, TextAlign};
use be_sdk_beui::{
    BlockFilter, BlockInfo, BlockParent, BlockQuery, Editor, EditorExt, LiveExt, OpenRequest,
    PagePlace, PickAnchor, PickPurpose, Press, block_icon_color, phone_layout,
};
use be_type_workspace::FolderContent;
use uuid::Uuid;

use super::arrange::Extent;
use super::bar::{add_new, adds_to, scaled, sorted_by};
use super::icons::Cards;
use super::menu::RowTools;
use super::rows::{Listing, OFFLINE, Row, RowKey, Standing, nothing_in, recent_tabs};
use super::ui::{FilesCollection, RowTree};

/// Under which the tools of a page lie below its title.
const NARROW: f32 = 640.0;
/// How far up a folder's path is told.
const DEEPEST: usize = 64;
const KIND_WIDTH: Size = Size::Custom(96.0);
const WIDE_PADDING: Space = Space::Xl3;
const PHONE_PADDING: Space = Space::Xl;

#[component]
pub(crate) fn FolderPage(
    tools: RowTools,
    menu: Memo<Vec<MenuNode>>,
    selected: Signal<Vec<RowKey>>,
    selecting: Signal<bool>,
    content_node: NodeRef,
) -> NodeId {
    let RowTools {
        editor,
        tree,
        arrangements,
        ..
    } = tools;
    let id = editor.block_id();
    let phone = phone_layout();
    let grid = create_memo(move || arrangements.grid(id));
    let rows = create_memo(move || match arrangements.extent(id, false) {
        Extent::Small => TreeSize::Compact,
        Extent::Large => TreeSize::Pictured,
    });
    let cards = create_memo(move || match arrangements.extent(id, true) {
        Extent::Small => TileSize::Small,
        Extent::Large => TileSize::Large,
    });
    let outline = tree.outline();
    let shown = create_memo(move || {
        outline.with(|rows| rows.iter().map(|row| row.key.clone()).collect::<Vec<_>>())
    });
    let padding = create_memo(move || {
        Padding::all(match phone.get() {
            true => PHONE_PADDING,
            false => WIDE_PADDING,
        })
    });
    let adds = adds_to(tools);
    let above = BuildFn::new(move || {
        view! {
            <List spacing=Space::None>
                <Frame padding={Padding::ZERO.bottom(Space::Lg)}>
                    <PageTop tools menu adds grid />
                </Frame>
                <Instead tools adds />
            </List>
        }
    });
    let control = use_text_room(Size::Control);
    let foot = create_memo(move || {
        Padding::ZERO.bottom(match phone.get() {
            true => Space::Custom(control.get().px() + 2.0 * PHONE_PADDING.px()),
            false => Space::None,
        })
    });
    let highlighted = create_signal(None::<RowKey>);
    view! {
        <Layers>
            <Frame padding={foot}>
                <FilesCollection
                    tools
                    highlighted
                    selected
                    selecting
                    content_node
                    @test_id={"file-tree.page"}
                >||
                    <Dynamic value={grid}>|grid: bool| {
                        match grid {
                            false => view! {
                                <RowTree
                                    tools
                                    size={rows}
                                    shown
                                    filter={create_memo(String::new)}
                                    padding
                                    above={move || above.call()}
                                />
                            },
                            true => view! {
                                <Cards
                                    tools
                                    size={cards}
                                    shown
                                    padding
                                    above={move || above.call()}
                                />
                            },
                        }
                    }</Dynamic>
                </FilesCollection>
            </Frame>
            <Show value={phone}>
                <PageFoot tools adds />
            </Show>
        </Layers>
    }
}

/// The row of what the page is of.
fn itself(tools: RowTools) -> Memo<Option<Row>> {
    let tree = tools.tree;
    tree.row(move || tree.root().unwrap_or(RowKey::Block(Vec::new())))
}

fn name_of(row: Memo<Option<Row>>) -> Memo<String> {
    create_memo(move || {
        row.with(|row| row.as_ref().map(|row| row.label.clone()))
            .unwrap_or_default()
    })
}

/// What the page starts with. On a phone the dock's bar has its name and its menu, and New is at the
/// bottom (`PageFoot`).
#[component]
fn PageTop(
    tools: RowTools,
    menu: Memo<Vec<MenuNode>>,
    adds: Memo<Option<BlockParent>>,
    grid: Memo<bool>,
) -> NodeId {
    let phone = phone_layout();
    view! {
        <Container>|_size| {
            let narrow = narrower_than(NARROW);
            let shape = create_memo(move || (phone.get(), narrow.get()));
            view! {
                <List spacing=Space::Sm>
                    <Dynamic value={shape}>|shape: (bool, bool)| {
                        match shape {
                            (true, _) => view! {
                                <List
                                    direction=Direction::Horizontal
                                    align=Align::Center
                                    spacing=Space::Sm
                                >
                                    <ListItem grow=1.0>
                                        <Path tools />
                                    </ListItem>
                                    <Arranging tools menu grid />
                                </List>
                            },
                            (false, true) => view! {
                                <List spacing=Space::Sm>
                                    <Path tools />
                                    <Title tools />
                                    <List
                                        direction=Direction::Horizontal
                                        align=Align::Center
                                        spacing=Space::Sm
                                    >
                                        <Arranging tools menu grid />
                                        <ListItem grow=1.0>
                                            <List
                                                direction=Direction::Horizontal
                                                justify=Justify::End
                                                spacing=Space::None
                                            >
                                                <NewButton tools adds wide=false />
                                            </List>
                                        </ListItem>
                                    </List>
                                </List>
                            },
                            (false, false) => view! {
                                <List spacing=Space::Sm>
                                    <Path tools />
                                    <List
                                        direction=Direction::Horizontal
                                        align=Align::Center
                                        spacing=Space::Md
                                    >
                                        <ListItem grow=1.0>
                                            <Title tools />
                                        </ListItem>
                                        <Arranging tools menu grid />
                                        <NewButton tools adds wide=false />
                                    </List>
                                </List>
                            },
                        }
                    }</Dynamic>
                </List>
            }
        }</Container>
    }
}

/// The folders this one is in, from the outermost, each of which a press opens, or what the section is
/// of.
#[component]
fn Path(tools: RowTools) -> NodeId {
    let editor = tools.editor;
    let above = folders_above(editor);
    let ids = create_memo(move || {
        above.with(|above| above.iter().map(|(id, _)| *id).collect::<Vec<_>>())
    });
    let says = (tools.tree.section() == Some(FilesSection::Unfiled))
        .then_some("Blocks made without choosing a folder.");
    view! {
        <List direction=Direction::Horizontal align=Align::Center spacing=Space::Xs2>
            {says.map(|says| view! {
                <ListItem shrink=1.0>
                    <Text style=TextStyle::CAPTION>{says}</Text>
                </ListItem>
            })}
            <ForEach value={ids}>|id: Uuid| {
                let name = create_memo(move || {
                    above.with(|above| {
                        let held = above.iter().find(|(held, _)| *held == id);
                        held.map(|(_, name)| name.clone()).unwrap_or_default()
                    })
                });
                view! {
                    <ListItem shrink=1.0>
                        <Pressable
                            label={move || format!("Open {}", name.get())}
                            padding={Padding::symmetric(Space::Xs, Space::Xs2)}
                            radius=Radius::Row
                            on_click={move || open_folder(editor, id)}
                            @test_id={format!("file-tree.path.{id}")}
                        >|_handle|
                            <Text color=TextColor::Muted overflow=Overflow::Ellipsis>{name}</Text>
                        </Pressable>
                    </ListItem>
                    <Text color=TextColor::Muted>"/"</Text>
                }
            }</ForEach>
        </List>
    }
}

/// The folders the page's own is in, by name, as far as this account sees them.
fn folders_above(editor: Editor) -> Memo<Vec<(Uuid, String)>> {
    let listings =
        KeyedItems::new(move |id| Rc::new(Listing::watch(editor, BlockQuery::Block(id), Some)));
    create_memo(move || {
        let types = editor.block_types().get();
        let mut above: Vec<(Uuid, String)> = Vec::new();
        let mut asked = Vec::new();
        let mut at = editor.info(editor.block_id()).get();
        while above.len() < DEEPEST
            && let Some(BlockParent::Block(parent)) = at.and_then(|info| info.parent)
        {
            asked.push(parent);
            at = listings
                .entry(parent)
                .read()
                .ok()
                .and_then(|mut read| read.pop());
            // A section's own block is kept in the account's settings, which is no place of theirs.
            at = at.filter(|info| {
                info.access.can_view() && types.press(info.block_type) == Press::Zoom
            });
            if let Some(info) = &at {
                above.push((parent, info.label(types.as_ref()).name));
            }
        }
        above.reverse();
        listings.retain(&asked);
        above
    })
}

fn open_folder(editor: Editor, id: Uuid) {
    let Some(info) = untrack(|| editor.info(id).get()) else {
        return;
    };
    editor.open(OpenRequest {
        via: info.parent.and_then(BlockParent::block),
        editor: Some(be_block::FILES_EDITOR),
        page: Some(PagePlace::Over),
        ..OpenRequest::of(id, info.block_type)
    });
}

#[component]
fn Title(tools: RowTools) -> NodeId {
    let row = itself(tools);
    let glyph = create_memo(move || row.with(|row| row.as_ref().and_then(|row| row.glyph)));
    let theme = use_theme();
    let color = create_memo(move || {
        block_icon_color(
            &theme,
            row.with(|row| row.as_ref().and_then(|row| row.icon_color)),
        )
    });
    view! {
        <List direction=Direction::Horizontal align=Align::Center spacing=Space::Md>
            <Show value={move || glyph.with(Option::is_some)}>
                <Text size=TextSize::Page color={color}>
                    <Icon glyph />
                </Text>
            </Show>
            <ListItem shrink=1.0>
                <Text
                    style=TextStyle::PAGE
                    overflow=Overflow::Ellipsis
                    @test_id={"file-tree.title"}
                >
                    {name_of(row)}
                </Text>
            </ListItem>
        </List>
    }
}

/// How the page lists what it holds: in which order and how large, and as rows or as cards. And what
/// is done to the folder itself.
#[component]
fn Arranging(tools: RowTools, menu: Memo<Vec<MenuNode>>, grid: Memo<bool>) -> NodeId {
    // A phone's bar has the menu.
    let phone = phone_layout();
    let more = create_memo(move || !phone.get() && !menu.with(Vec::is_empty));
    let RowTools {
        editor,
        arrangements,
        ..
    } = tools;
    let id = editor.block_id();
    let order = create_memo(move || arrangements.sort(id).label().to_owned());
    let choices = create_memo(move || {
        sorted_by(arrangements, id)
            .chain([MenuNode::Separator])
            .chain(scaled(arrangements, id, grid.get()))
            .collect::<Vec<_>>()
    });
    view! {
        <Toolbar label="Folder" spacing=Space::Sm>||
            <Button
                label={order}
                description="How this folder is ordered, and how large it is shown"
                glyph=ICON_ARROW_UP_DOWN
                menu={view! {
                    <MenuNodes nodes={choices} test_prefix="view" />
                }}
                @test_id={"file-tree.order"}
            />
            <SegmentedControl
                label="Shown as"
                selected={Binding::new(grid, move |grid: bool| arrangements.show_as(id, grid))}
                options={view! {
                    <ChoiceItem
                        value=false
                        label="List"
                        glyph=ICON_LIST
                        @test_id={"file-tree.display.list"}
                    />
                    <ChoiceItem
                        value=true
                        label="Grid"
                        glyph=ICON_LAYOUT_GRID
                        @test_id={"file-tree.display.grid"}
                    />
                }}
            />
            <Show value={more}>
                <Button
                    label="More"
                    icon_only=true
                    glyph=ICON_ELLIPSIS
                    menu={view! {
                        <MenuNodes nodes={menu} test_prefix="more" />
                    }}
                    @test_id={"file-tree.page.more"}
                />
            </Show>
        </Toolbar>
    }
}

/// Adds to the page's folder, which it names.
#[component]
fn NewButton(
    tools: RowTools,
    adds: Memo<Option<BlockParent>>,
    wide: bool,
) -> DynamicSegment<ListItem> {
    let name = name_of(itself(tools));
    view! {
        <Show value={move || adds.with(Option::is_some)}>
            <Button
                role=ButtonRole::Primary
                label={move || format!("New in {}", name.get())}
                glyph=ICON_PLUS
                wide
                on_click={move || add_new(tools, adds.get_untracked())}
                @test_id={"file-tree.new"}
            />
        </Show>
    }
}

/// What a phone's page has at the bottom, over what it lists.
#[component]
fn PageFoot(tools: RowTools, adds: Memo<Option<BlockParent>>) -> NodeId {
    let editor = tools.editor;
    let recent = recent_tabs(editor, create_memo(|| false));
    // Asked for before Search is pressed, which has nothing to offer until it is read.
    create_effect(move || recent.track());
    let search = move || {
        let tabs = recent.get_untracked().unwrap_or_default();
        let recent = tabs.into_iter().flatten().map(|held| held.block);
        go_to(editor, recent.collect());
    };
    view! {
        <Frame align={Align2::new(Align::Stretch, Align::End)}>
            <Frame padding=PHONE_PADDING>
                <List direction=Direction::Horizontal align=Align::Center spacing=Space::Md>
                    <Button
                        label="Search"
                        icon_only=true
                        glyph=ICON_SEARCH
                        on_click={search}
                        @test_id={"file-tree.search"}
                    />
                    <ListItem grow=1.0>
                        <List spacing=Space::None>
                            <NewButton tools adds wide=true />
                        </List>
                    </ListItem>
                </List>
            </Frame>
        </Frame>
    }
}

/// Asks where to go, of what was shown lately, `recent`, or any other by its name or what it says, or
/// made here, and opens that.
fn go_to(editor: Editor, recent: Vec<Uuid>) {
    let filter = BlockFilter {
        purpose: PickPurpose::GoTo {
            place: BlockParent::Block(editor.block_id()),
            recent,
        },
        ..BlockFilter::default()
    };
    let anchor = PickAnchor::of_action(editor);
    editor.pick_block(filter, anchor, move |picked| {
        editor.open(OpenRequest {
            at: picked.at.clone(),
            keyboard: true,
            ..OpenRequest::of(picked.block_id, picked.block_type)
        });
        if picked.wants_a_name() {
            editor.rename_block(picked.block_id, PickAnchor::Centre);
        }
    });
}

/// What the page says while it has nothing to list.
#[derive(Clone, PartialEq)]
enum Says {
    Nothing,
    Line(&'static str, String),
    Failed(String),
    Empty,
}

/// Why no rows are there, in their place, and what would fill an empty folder.
#[component]
fn Instead(tools: RowTools, adds: Memo<Option<BlockParent>>) -> NodeId {
    let RowTools { editor, tree, .. } = tools;
    let section = tree.section();
    let standing = tree.standing();
    let info = editor.info(editor.block_id()).signal();
    let says = create_memo(move || {
        let standing = standing.get();
        if standing == Standing::Listed {
            return Says::Nothing;
        }
        let kept = |info: &BlockInfo| (!info.access.can_view(), info.out_of_reach);
        let (barred, offline) = info
            .with(|info| info.as_ref().filter(|_| section.is_none()).map(kept))
            .unwrap_or_default();
        let folder = info.with(|info| {
            let kind = info.as_ref().map(|info| info.block_type);
            let types = editor.block_types().get();
            kind.is_some_and(|kind| types.press(kind) == Press::Zoom)
        });
        let message = match (section, adds.get()) {
            (Some(FilesSection::Unfiled), _) => {
                "What is made without a place chosen for it is listed here."
            }
            (Some(FilesSection::Shared), _) => "What others share with you is listed here.",
            (Some(FilesSection::Deleted), _) => {
                "What you delete is listed here, and can be restored."
            }
            (None, Some(_)) => "",
            (None, None) if folder => "You can view this folder but not add to it.",
            (None, None) => "",
        };
        let title = match folder {
            true => "Empty folder",
            false => "Nothing here yet",
        };
        match standing {
            _ if barred => Says::Line(
                "You have no access to this folder",
                "Ask whoever shared this folder.".to_owned(),
            ),
            _ if offline => Says::Line(OFFLINE, String::new()),
            Standing::Listed | Standing::Waiting => Says::Nothing,
            Standing::Loading => Says::Line("Loading…", String::new()),
            Standing::Failed(why) => Says::Failed(why),
            Standing::Empty if adds.get().is_some() => Says::Empty,
            Standing::Empty => Says::Line(section.map_or(title, nothing_in), message.to_owned()),
        }
    });
    view! {
        <List spacing=Space::None>
            <Dynamic value={says}>|says: Says| {
                match says {
                    Says::Nothing => view! {
                        <List spacing=Space::None />
                    },
                    Says::Line(title, message) => view! {
                        <EmptyState title message @test_id={"file-tree.empty"} />
                    },
                    Says::Failed(why) => view! {
                        <EmptyState
                            title="Couldn't load this folder"
                            message={why}
                            action={view! {
                                <Button
                                    label="Try again"
                                    on_click={move || editor.try_again()}
                                    @test_id={"file-tree.try-again"}
                                />
                            }}
                            @test_id={"file-tree.empty"}
                        />
                    },
                    Says::Empty => view! {
                        <EmptyState
                            title={section.map_or("Empty folder", nothing_in)}
                            action={view! {
                                <Kinds tools adds />
                            }}
                            @test_id={"file-tree.empty"}
                        />
                    },
                }
            }</Dynamic>
        </List>
    }
}

/// A kind of block that New makes.
#[derive(Clone, PartialEq)]
struct Kind {
    block_type: Uuid,
    name: String,
    glyph: Option<Glyph>,
    color: Option<Color32>,
}

/// The common kinds as tiles, each of which makes one in the page's folder.
#[component]
fn Kinds(tools: RowTools, adds: Memo<Option<BlockParent>>) -> NodeId {
    let (editor, picker) = (tools.editor, tools.picker);
    let kinds = create_memo(move || {
        let types = editor.block_types().get();
        let mut common: Vec<_> = types
            .templates()
            .iter()
            .filter(|template| template.common.is_some())
            .collect();
        common.sort_by_key(|template| template.common);
        let folder = types.display_name(FolderContent::CONTENT_TYPE).map(|name| {
            let kind = FolderContent::CONTENT_TYPE;
            (kind, name.to_owned(), types.icon(kind), types.color(kind))
        });
        let common = common.into_iter().map(|template| {
            let name = template.name.clone();
            (template.block_type, name, template.icon, template.color)
        });
        folder
            .into_iter()
            .chain(common)
            .map(|(block_type, name, glyph, color)| Kind {
                block_type,
                name,
                glyph,
                color: color.map(|[r, g, b]| Color32::from_rgb(r, g, b)),
            })
            .collect::<Vec<_>>()
    });
    view! {
        <List direction=Direction::Horizontal wrap=true justify=Justify::Center spacing=Space::Xs>
            <ForEach value={kinds} key={|kind: &Kind| kind.block_type}>|kind: ReadSignal<Kind>| {
                let name = create_memo(move || kind.with(|kind| kind.name.clone()));
                let block_type = kind.with_untracked(|kind| kind.block_type);
                let make = move || {
                    if let Some(place) = adds.get_untracked() {
                        let anchor = PickAnchor::of_action(editor);
                        picker.make(editor, place, block_type, anchor);
                    }
                };
                view! {
                    <Pressable
                        label={move || format!("New {}", name.get())}
                        padding=Space::Md
                        radius=Radius::Group
                        on_click={make}
                        @test_id={format!("file-tree.make.{block_type}")}
                    >|_handle|
                        <Frame width=KIND_WIDTH>
                            <List align=Align::Center spacing=Space::Sm>
                                <IconTile
                                    glyph={move || kind.with(|kind| kind.glyph)}
                                    color={move || kind.with(|kind| kind.color)}
                                />
                                <Text
                                    size=TextSize::Detail
                                    overflow=Overflow::Ellipsis
                                    align=TextAlign::Center
                                >
                                    {name}
                                </Text>
                            </List>
                        </Frame>
                    </Pressable>
                }
            }</ForEach>
        </List>
    }
}
