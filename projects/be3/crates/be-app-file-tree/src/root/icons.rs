//! What a page of the files shows of a block beside its name: its picture, on a card or at the start of
//! a row.

use be_sdk_beui::be_block_content::metadata::ICON_COLOR;
use be_sdk_beui::be_sdk_ui::BlockTypes as _;
use be_sdk_beui::beui::icons::{Glyph, ICON_FILE, ICON_FOLDER};
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_sdk_beui::beui::{Align, Align2, Color32, Direction, ImageFit, NodeId, Overflow, Track};
use be_sdk_beui::{
    BlockQuery, ChildBlock, ChildMode, ChildPreview, ChildState, ChildTarget, Editor, LiveExt,
    block_icon_color, label_glyph,
};
use uuid::Uuid;

use super::marks::Marks;
use super::menu::RowTools;
use super::rows::{Row, RowKey};
use super::ui::{detail, name_color, name_weight, row_test_id};

/// How many of a folder's children its picture shows.
const INSIDE: usize = 4;
/// How large a picture at the start of a row is, and how far its name is from it beyond the row's own
/// spacing.
const IN_ROW: Size = Size::Touch;
pub(crate) const ROW_MARGIN: Padding = Padding::ZERO.right(Space::Sm);

/// What the page lists as cards, below `above`.
#[component]
pub(crate) fn Cards(
    tools: RowTools,
    size: Memo<TileSize>,
    shown: Memo<Vec<RowKey>>,
    padding: Memo<Padding>,
    above: BuildFn<NodeId>,
) -> NodeId {
    let tree = tools.tree;
    view! {
        <CollectionGrid
            keys={shown}
            container={tree.root()}
            size
            padding
            above={move || above.call()}
            entry_test_id={|key: RowKey| row_test_id(&key)}
            leading={move |tile: CollectionEntryHandle<RowKey>| {
                let row = tree.row(move || tile.key.get());
                view! {
                    <ListItem grow=1.0>
                        <Dynamic value={size}>|size: TileSize|
                            <BlockPicture editor={tools.editor} row at=PictureAt::Card(size) />
                        </Dynamic>
                    </ListItem>
                }
            }}
        >|tile: CollectionEntryHandle<RowKey>|
            <CardFoot tools row={tree.row(move || tile.key.get())} item={tile} size />
        </CollectionGrid>
    }
}

/// The name of a card's block with what its row alone says of it, such as why it can't be opened, and on
/// a large one with its marks, its icon and what it is.
#[component]
fn CardFoot(
    tools: RowTools,
    row: Memo<Option<Row>>,
    item: CollectionEntryHandle<RowKey>,
    size: Memo<TileSize>,
) -> NodeId {
    let label = create_memo(move || {
        row.with(|row| {
            row.as_ref()
                .map(|row| row.label.clone())
                .unwrap_or_default()
        })
    });
    let (detail, ..) = detail(tools, row);
    let large = create_memo(move || size.get() == TileSize::Large);
    let said = create_memo(move || {
        large.get() || row.with(|row| row.as_ref().is_some_and(|row| row.detail.is_some()))
    });
    let theme = use_theme();
    let glyph = create_memo(move || row.with(|row| row.as_ref().map(glyph_of)));
    let color = create_memo(move || {
        block_icon_color(
            &theme,
            row.with(|row| row.as_ref().and_then(|row| row.icon_color)),
        )
    });
    view! {
        <List direction=Direction::Horizontal align=Align::Center spacing=Space::Sm>
            <Show value={large}>
                <Text color={color}>
                    <Icon glyph={glyph} />
                </Text>
            </Show>
            <ListItem grow=1.0>
                <List spacing=Space::None>
                    <Text
                        color={name_color(row)}
                        weight={name_weight(row)}
                        overflow=Overflow::Ellipsis
                    >
                        {label}
                    </Text>
                    <Show value={said}>
                        <Text style=TextStyle::CAPTION overflow=Overflow::Ellipsis>{detail}</Text>
                    </Show>
                </List>
            </ListItem>
            <Show value={large}>
                <List direction=Direction::Horizontal align=Align::Center spacing=Space::Xs>
                    <Marks tools row item />
                </List>
            </Show>
        </List>
    }
}

/// The block's icon. A kind with none of its own still shows as a folder or a file.
fn glyph_of(row: &Row) -> Glyph {
    let plain = match row.expandable || row.is_container() {
        true => ICON_FOLDER,
        false => ICON_FILE,
    };
    row.glyph.unwrap_or(plain)
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum PictureAt {
    Row,
    Card(TileSize),
}

/// The block's picture: for a folder the icons of its first children, else its thumbnail, drawn as its
/// preview (projects/be3/guides/blocks/host.md), and until that comes, or for a block whose editor
/// draws none, its thumbhash, else its icon in its color. Each asks for its own, so only what is built
/// is drawn: one scrolled away drops its place, and its picture's turn with it.
#[component]
pub(crate) fn BlockPicture(editor: Editor, row: Memo<Option<Row>>, at: PictureAt) -> NodeId {
    let filled = create_memo(move || {
        row.with(|row| {
            let row = row.as_ref()?;
            let folder = row.is_container() && row.references > 0 && row.access.can_view();
            row.id.filter(|_| folder && !row.marked_deleted)
        })
    });
    view! {
        <Dynamic value={filled}>|folder: Option<Uuid>| {
            match folder {
                Some(folder) => view! {
                    <Inside editor folder at />
                },
                None => view! {
                    <Pictured editor row at />
                },
            }
        }</Dynamic>
    }
}

/// The icons of what `folder` holds first.
#[component]
fn Inside(editor: Editor, folder: Uuid, at: PictureAt) -> NodeId {
    let ids = editor.block_ids(BlockQuery::References(folder)).signal();
    let first = create_memo(move || {
        let mut ids = ids.get().unwrap_or_default();
        ids.truncate(INSIDE);
        ids
    });
    let theme = use_theme();
    let icon = move |id: Uuid| {
        let info = editor.info(id).signal();
        let glyph = create_memo(move || {
            info.with(|info| {
                let label = info.as_ref()?.label(editor.block_types().get().as_ref());
                label_glyph(&label)
            })
        });
        let color = create_memo(move || {
            let color = info.with(|info| {
                let info = info.as_ref()?;
                let chosen = info.metadata.get(&ICON_COLOR);
                chosen.or_else(|| editor.block_types().get().color(info.block_type))
            });
            block_icon_color(&theme, color)
        });
        view! {
            <Text
                size={match at {
                    PictureAt::Row => TextSize::Small,
                    PictureAt::Card(_) => TextSize::Name,
                }}
                color
            >
                <Icon glyph={move || Some(glyph.get().unwrap_or(ICON_FILE))} />
            </Text>
        }
    };
    match at {
        // Two and two.
        PictureAt::Row => view! {
            <Frame padding={ROW_MARGIN}>
                <Frame
                    width={IN_ROW}
                    height={IN_ROW}
                    radius=Radius::Group
                    fill=ColorRole::Control
                    align={Align2::CENTER}
                >
                    <Grid
                        columns={vec![Track::Intrinsic; 2]}
                        column_spacing=Space::Xs
                        row_spacing=Space::Xs
                    >
                        <ForEach value={first}>|id: Uuid| { icon(id) }</ForEach>
                    </Grid>
                </Frame>
            </Frame>
        },
        PictureAt::Card(_) => view! {
            <Frame align={Align2::CENTER}>
                <List direction=Direction::Horizontal spacing=Space::Md>
                    <ForEach value={first}>|id: Uuid| { icon(id) }</ForEach>
                </List>
            </Frame>
        },
    }
}

#[component]
fn Pictured(editor: Editor, row: Memo<Option<Row>>, at: PictureAt) -> NodeId {
    let thumbhash = create_memo(move || row.with(|row| row.as_ref()?.thumbhash.clone()));
    let glyph = create_memo(move || row.with(|row| row.as_ref().map(glyph_of)));
    let color = create_memo(move || row.with(|row| row.as_ref().and_then(|row| row.icon_color)));
    let theme = use_theme();
    let target = create_memo(move || {
        row.with(|row| {
            let row = row.as_ref()?;
            let there = !row.deleted && !row.marked_deleted;
            there.then_some(ChildTarget::new(row.id?, row.block_type))
        })
    });
    let preview = create_signal(ChildPreview::Waiting);
    let heard = move |state: ChildState| {
        if preview.get_untracked() != state.preview {
            preview.set(state.preview);
        }
    };
    // One the host has said nothing of yet reads as hosted.
    let waits = create_memo(move || {
        let waiting = matches!(preview.get(), ChildPreview::Waiting | ChildPreview::Hosted);
        waiting && target.with(Option::is_some)
    });
    let late = create_signal(false);
    let grace = create_timer(move || {
        late.set(true);
        None
    });
    let hidden = paused();
    create_effect(move || {
        late.set(false);
        // From when the page shows: a picture is asked for only then.
        match waits.get() && !hidden.is_some_and(|hidden| hidden.get()) {
            true => grace.start(LOADING_GRACE),
            false => grace.stop(),
        }
    });
    // E-paper flashes where a picture takes the place of an icon: the place is empty for one that comes soon.
    let stands_in = create_memo(move || match waits.get() {
        true => !theme.lined.get() || late.get(),
        false => !matches!(preview.get(), ChildPreview::Image(_)),
    });
    let layers = view! {
        <Layers>
            <Show value={stands_in}>
                <Show
                    value={move || thumbhash.with(Option::is_some)}
                    fallback={move || match at {
                        PictureAt::Row => view! {
                            <IconTile
                                glyph
                                color={move || color.get().map(|[r, g, b]| Color32::from_rgb(r, g, b))}
                            />
                        },
                        PictureAt::Card(size) => view! {
                            <Frame align={Align2::CENTER}>
                                <Text
                                    size={size.icon()}
                                    color={move || block_icon_color(&theme, color.get())}
                                >
                                    <Icon glyph={glyph} />
                                </Text>
                            </Frame>
                        },
                    }}
                >
                    <Picture image=None thumbhash fit=ImageFit::Cover />
                </Show>
            </Show>
            <ChildBlock
                editor
                block={target}
                mode=ChildMode::Preview
                labelled=false
                on_state={heard}
            />
        </Layers>
    };
    match at {
        PictureAt::Row => view! {
            <Frame padding={ROW_MARGIN}>
                <Frame width={IN_ROW} height={IN_ROW} radius=Radius::Group clip=true>
                    {layers}
                </Frame>
            </Frame>
        },
        PictureAt::Card(_) => layers,
    }
}
