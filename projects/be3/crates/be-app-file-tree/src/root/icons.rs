use std::collections::HashSet;

use be_sdk_beui::beui::icons::{ICON_FILE, ICON_FOLDER};
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_sdk_beui::beui::{Align, ImageFit, NodeId, Overflow, TextAlign};
use be_sdk_beui::{
    ChildBlock, ChildMode, ChildPreview, ChildState, ChildTarget, Editor, block_icon_color,
};

use super::menu::RowTools;
use super::rows::{Row, RowKey};
use super::ui::{PADDING, row_test_id};
use super::zoom::{Focus, zooms};

/// A container's children as a grid of icons, in place of the tree.
#[component]
pub(crate) fn IconGrid(
    tools: RowTools,
    size: TileSize,
    focus: Memo<Option<Focus>>,
    shown: Memo<Vec<RowKey>>,
) -> NodeId {
    // The rows' places, and the one row a note shows: another row's change runs neither.
    let (places, finding) = (tools.tree.outline(), tools.tree);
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
    let container =
        create_memo(move || focus.with(|focus| focus.as_ref().map(|focus| focus.row.key.clone())));
    view! {
        <List spacing=Space::None>
            <Show value={note}>|note: ReadSignal<String>|
                <Frame padding={Padding::ZERO.top(PADDING).left(PADDING).right(PADDING)}>
                    <Text style=TextStyle::CAPTION @test_id={"file-tree.icons.note"}>{note}</Text>
                </Frame>
            </Show>
            <ListItem grow=1.0>
                <CollectionGrid
                    keys={tiles}
                    container
                    size
                    padding=PADDING
                    entry_test_id={|key: RowKey| row_test_id(&key)}
                    leading={move |tile: CollectionEntryHandle<RowKey>| view! {
                        <TilePicture
                            editor={tools.editor}
                            row={tools.tree.row(move || tile.key.get())}
                            size
                        />
                    }}
                >|tile: CollectionEntryHandle<RowKey>|
                    <TileName row={tools.tree.row(move || tile.key.get())} item={tile.item} size />
                </CollectionGrid>
            </ListItem>
        </List>
    }
}

#[component]
fn TileName(row: Memo<Option<Row>>, item: Memo<CollectionItem>, size: TileSize) -> NodeId {
    let label = create_memo(move || item.with(|item| item.label.clone()));
    let kind = create_memo(move || item.with(|item| item.description.clone()));
    let muted = create_memo(move || {
        row.with(|row| {
            row.as_ref()
                .is_none_or(|row| row.automatic || row.marked_deleted)
        })
    });
    view! {
        <List align=Align::Center spacing=Space::Xs>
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
            <Show value={move || size == TileSize::Large}>
                <Text style=TextStyle::CAPTION align=TextAlign::Center overflow=Overflow::Ellipsis>
                    {kind}
                </Text>
            </Show>
        </List>
    }
}

/// The block's picture: its thumbnail, drawn as its preview (projects/be3/guides/blocks/host.md), and
/// until that comes, or for a block whose editor draws none, its thumbhash in large icons, else
/// its icon in its color. Each tile asks for its own, so the grid's virtualization decides what
/// is drawn: a tile scrolled away drops its place, and its picture's turn with it.
#[component]
fn TilePicture(editor: Editor, row: Memo<Option<Row>>, size: TileSize) -> Children<ListItem> {
    let thumbhash = create_memo(move || {
        row.get()
            .and_then(|row| row.thumbhash)
            .filter(|_| size == TileSize::Large)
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
    let theme = use_theme();
    let color = create_memo(move || {
        let color = row.with(|row| row.as_ref().and_then(|row| row.icon_color));
        block_icon_color(&theme, color)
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
    Children::from([into_segment(view! {
        <Layers>
            <Show value={move || !pictured.get()}>
                <Show
                    value={move || thumbhash.with(Option::is_some)}
                    fallback={move || view! {
                        <Text size={size.icon()} color={color} align=TextAlign::Center>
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
            <Frame width={size.picture()} height={size.picture()}>
                <ChildBlock
                    editor={editor}
                    block={target}
                    mode=ChildMode::Preview
                    labelled=false
                    on_state={heard}
                />
            </Frame>
        </Layers>
    })])
}
