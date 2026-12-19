//! A container's children as a grid of icons, small or large, in place of the tree: beui's
//! `TileGrid`, one Tab stop with the arrows inside it, each tile with its row's menu and
//! taking pastes and drags as its row does: a tile carried onto a folder's tile moves there,
//! among its siblings it is reordered, and a block carried in from elsewhere drops onto a
//! folder's tile (`arrival` in `ui.rs` asks the grid's `drag_over`).

use std::collections::HashSet;

use be_sdk_beui::beui::ClipItem;
use be_sdk_beui::beui::clipboard::formats;
use be_sdk_beui::beui::icons::{ICON_FILE, ICON_FOLDER};
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_sdk_beui::beui::{Color32, ImageFit, Key, KeyPhase, NodeId, TextAlign};
use be_sdk_beui::{ChildBlock, ChildMode, ChildPreview, ChildState, ChildTarget, Editor};
use beui::{Align, Justify, Overflow};

use super::arrange::Display;
use super::menu::{RowMenu, RowTools, paste_into};
use super::rows::{Row, RowKey};
use super::ui::{PADDING, row_kind, row_test_id};
use super::zoom::{Focus, zooms};

const TILE_SPACING: Space = Space::Sm;

/// A tile's size, its picture's and its icon's.
#[derive(Clone, Copy)]
struct Shape {
    width: f32,
    height: f32,
    picture: f32,
    icon: TextSize,
    kind_shown: bool,
}

impl Shape {
    fn of(display: Display) -> Self {
        match display {
            Display::LargeIcons => Self {
                width: 124.0,
                height: 128.0,
                picture: 76.0,
                icon: TextSize::Xl4,
                kind_shown: true,
            },
            Display::SmallIcons | Display::Tree => Self {
                width: 76.0,
                height: 68.0,
                picture: 32.0,
                icon: TextSize::Xl2,
                kind_shown: false,
            },
        }
    }
}

#[component]
pub(crate) fn IconGrid(
    tools: RowTools,
    display: Display,
    focus: Memo<Option<Focus>>,
    shown: Memo<Vec<RowKey>>,
    selected: Memo<Option<RowKey>>,
    outline: Func<RowKey, Option<ColorRole>>,
    on_open: Callback<RowKey>,
    on_drag_start: Callback<RowKey>,
) -> NodeId {
    let shape = Shape::of(display);
    // The rows' places, and the one row a note shows: another row's change runs neither.
    let (places, finding) = (tools.tree.outline(), tools.tree);
    let editor = tools.editor;
    let renaming = tools.renaming;
    // What the container holds directly: a filter keeps a folder holding a match, as the tree
    // does, and the folder is opened to see it.
    let tiles = create_memo(move || {
        let depth = focus.with(|focus| focus.as_ref().map(|focus| focus.depth + 1));
        shown.with(|shown| {
            let shown: HashSet<&RowKey> = shown.iter().collect();
            places.with(|rows| {
                rows.iter()
                    .filter(|row| Some(row.depth) == depth && row.id.is_some())
                    .filter(|row| shown.contains(&row.key))
                    .map(|row| row.key.clone())
                    .collect::<Vec<_>>()
            })
        })
    });
    // With nothing to show, what the tree would say in its place: still loading, empty, or
    // why it could not be listed.
    let note = create_memo(move || {
        let depth = focus.with(|focus| focus.as_ref().map(|focus| focus.depth + 1));
        if !tiles.with(Vec::is_empty) {
            return None;
        }
        let key = places.with(|rows| {
            rows.iter()
                .find(|row| Some(row.depth) == depth && row.id.is_none())
                .map(|row| row.key.clone())
        })?;
        finding.find(&key).map(|row| row.label)
    });
    let tree = tools.tree;
    let row_of = move |key: &RowKey| tree.find(key);
    let item = move |key: RowKey| {
        let row = row_of(&key);
        TileItem {
            label: row
                .as_ref()
                .map(|row| row.label.clone())
                .unwrap_or_default(),
            description: row.map(|row| row_kind(editor, &row)).unwrap_or_default(),
        }
    };
    let editing = renaming.editing();
    view! {
        <List spacing=Space::None>
            <Show value={note}>|note: ReadSignal<String>|
                <Frame padding={Padding::ZERO.top(PADDING).left(PADDING).right(PADDING)}>
                    <Text style=TextStyle::CAPTION @test_id={"file-tree.icons.note"}>{note}</Text>
                </Frame>
            </Show>
            <ListItem grow=1.0>
                <TileGrid
                    api={tools.grid_api}
                    keys={tiles}
                    item={item}
                    selected={selected}
                    spacing=TILE_SPACING
                    padding=PADDING
                    tile_test_id={move |key: RowKey| format!("{}.row", row_test_id(&key))}
                    outline={outline}
                    reorder=true
                    menu={move |key: RowKey| view! {
                        <RowMenu tools key />
                    }}
                    pastes={move |key: RowKey| {
                        match row_of(&key).is_some_and(|row| row.can_add) {
                            true => vec![formats::BLOCKS.to_owned()],
                            false => Vec::new(),
                        }
                    }}
                    on_paste={move |(key, pasted): (RowKey, ClipItem)| {
                        paste_into(editor, row_of(&key), pasted)
                    }}
                    on_select={on_open}
                    on_edit={move |key: RowKey| renaming.start(key)}
                    on_drag_start={on_drag_start}
                >|face: TileFace<RowKey>| {
                    let key = face.key;
                    let row = tools.tree.row(key.clone());
                    let renamed = {
                        let key = key.clone();
                        create_memo(move || editing.with(|editing| editing.as_ref() == Some(&key)))
                    };
                    view! {
                        <Show
                            value={renamed}
                            fallback={move || view! {
                                <TileFace editor row shape />
                            }}
                        >
                            <TileRename tools row key={key.clone()} shape />
                        </Show>
                    }
                }</TileGrid>
            </ListItem>
        </List>
    }
}

#[component]
fn TileFace(editor: Editor, row: Memo<Option<Row>>, shape: Shape) -> NodeId {
    let label = create_memo(move || row.get().map(|row| row.label).unwrap_or_default());
    let muted = create_memo(move || {
        row.with(|row| {
            row.as_ref()
                .is_none_or(|row| row.automatic || row.marked_deleted)
        })
    });
    view! {
        <Frame width={Size::Custom(shape.width)} height={Size::Custom(shape.height)}>
            <List align=Align::Center justify=Justify::Center spacing=Space::Xs>
                <TilePicture editor row shape />
                <Text
                    align=TextAlign::Center
                    overflow=Overflow::Ellipsis
                    color={move || match muted.get() {
                        true => TextColor::Muted,
                        false => TextColor::Default,
                    }}
                >
                    {label}
                </Text>
                <Show value={move || shape.kind_shown}>
                    <TileKind editor row />
                </Show>
            </List>
        </Frame>
    }
}

/// The block's picture: its thumbnail, drawn as its preview (projects/be3/guides/blocks/host.md), and
/// until that comes, or for a block whose editor draws none, its thumbhash in large icons, else
/// its icon in its color. Each tile asks for its own, so the grid's virtualization decides what
/// is drawn: a tile scrolled away drops its place, and its picture's turn with it.
#[component]
fn TilePicture(editor: Editor, row: Memo<Option<Row>>, shape: Shape) -> NodeId {
    let thumbhash = create_memo(move || {
        row.get()
            .and_then(|row| row.thumbhash)
            .filter(|_| shape.kind_shown)
    });
    // A kind with no icon of its own still shows as a folder or a file.
    let glyph = create_memo(move || {
        row.get().map(|row| {
            row.glyph.unwrap_or(match row.expandable || zooms(&row) {
                true => ICON_FOLDER,
                false => ICON_FILE,
            })
        })
    });
    let color = create_memo(move || {
        row.with(|row| row.as_ref().and_then(|row| row.icon_color))
            .map_or(TextColor::Muted, |[r, g, b]| {
                TextColor::Custom(Color32::from_rgb(r, g, b).into())
            })
    });
    let target = create_memo(move || {
        row.get()
            .filter(|row| !row.deleted && !row.marked_deleted)
            .and_then(|row| Some(ChildTarget::new(row.id?, row.block_type)))
    });
    let pictured = create_signal(false);
    let heard = move |state: ChildState| {
        let shown = matches!(state.preview, ChildPreview::Image(_));
        if pictured.get_untracked() != shown {
            pictured.set(shown);
        }
    };
    view! {
        <Frame
            width={Size::Custom(shape.picture)}
            height={Size::Custom(shape.picture)}
            radius=Radius::Sm
            align={beui::Align2::CENTER}
        >
            <Layers>
                <Show value={move || !pictured.get()}>
                    <Show
                        value={move || thumbhash.with(Option::is_some)}
                        fallback={move || view! {
                            <Text size={shape.icon} color={color} align=TextAlign::Center>
                                <Icon glyph={glyph} />
                            </Text>
                        }}
                    >
                        <Picture
                            image=None
                            thumbhash={thumbhash}
                            fit=ImageFit::Cover
                            radius=Radius::Sm
                        />
                    </Show>
                </Show>
                <Frame width={Size::Custom(shape.picture)} height={Size::Custom(shape.picture)}>
                    <ChildBlock
                        editor={editor}
                        block={target}
                        mode=ChildMode::Preview
                        labelled=false
                        on_state={heard}
                    />
                </Frame>
            </Layers>
        </Frame>
    }
}

#[component]
fn TileKind(editor: Editor, row: Memo<Option<Row>>) -> NodeId {
    let detail = create_memo(move || {
        row.get()
            .filter(|row| row.id.is_some())
            .map(|row| row_kind(editor, &row))
            .unwrap_or_default()
    });
    view! {
        <Text style=TextStyle::CAPTION align=TextAlign::Center overflow=Overflow::Ellipsis>
            {detail}
        </Text>
    }
}

/// A tile's name edited in place, as a row's is: Enter keeps it, Escape or leaving the field
/// drops it.
#[component]
fn TileRename(tools: RowTools, row: Memo<Option<Row>>, key: RowKey, shape: Shape) -> NodeId {
    let renaming = tools.renaming;
    let typed = create_signal(row.get_untracked().map(|row| row.label).unwrap_or_default());
    let field = NodeRef::new();
    let (escape_key, submit_key, leave_key) = (key.clone(), key.clone(), key.clone());
    on_key(
        KeyAt::Node(field),
        KeyPhase::Capture,
        KeyReveal::Focus,
        move |event| {
            let escaped = event
                .press()
                .is_some_and(|press| press.pressed && press.key == Key::Escape);
            if escaped {
                renaming.finish(&escape_key);
            }
            escaped
        },
    );
    let submit = move |name: String| {
        let name = name.trim().to_owned();
        let unchanged = row.with_untracked(|row| row.as_ref().is_none_or(|row| row.label == name));
        match name.is_empty() || unchanged {
            true => renaming.finish(&submit_key),
            false => renaming.rename(&submit_key, &name),
        }
    };
    let left = move |focused: bool| {
        if !focused {
            renaming.finish(&leave_key);
        }
    };
    view! {
        <Frame width={Size::Custom(shape.width)} height={Size::Custom(shape.height)}>
            <List align=Align::Center justify=Justify::Center spacing=Space::Xs>
                <TilePicture editor={tools.editor} row shape />
                <TextInput
                    @node_ref={&field}
                    value={typed}
                    label="Name"
                    focused=true
                    select_on_focus=true
                    @test_id={format!("{}.rename", row_test_id(&key))}
                    on_submit={submit}
                    on_focus_change={left}
                />
            </List>
        </Frame>
    }
}
