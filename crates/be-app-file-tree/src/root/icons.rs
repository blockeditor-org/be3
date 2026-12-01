//! A container's children as a grid of icons, small or large, in place of the tree: one Tab
//! stop with the arrows inside it, as every group is (guides/beui_keyboard.md).

use std::collections::HashSet;

use be_sdk_beui::beui::accesskit::{Node, Role};
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_sdk_beui::beui::unstyled;
use be_sdk_beui::beui::{Color32, ImageFit, Key, KeyPhase, KeyPress, NodeId, TextAlign};
use beui::{Align, Direction, Justify, Overflow};

use super::arrange::Display;
use super::menu::{RowMenu, RowTools};
use super::rows::{Row, RowKey};
use super::ui::{PADDING, row_test_id};
use super::ui::row_kind;
use super::zoom::{Focus, zooms};
use be_sdk_beui::Editor;
use be_sdk_beui::beui::icons::{ICON_FILE, ICON_FOLDER};

const TILE_SPACING: Space = Space::Sm;
const TILE_PADDING: Space = Space::Xs;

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
                width: 132.0,
                height: 136.0,
                picture: 76.0,
                icon: TextSize::Xl4,
                kind_shown: true,
            },
            Display::SmallIcons | Display::Tree => Self {
                width: 84.0,
                height: 76.0,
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
    on_open: Callback<RowKey>,
) -> NodeId {
    let shape = Shape::of(display);
    let rows = tools.tree.rows();
    // What the container holds directly: a filter keeps a folder holding a match, as the tree
    // does, and the folder is opened to see it.
    let tiles = create_memo(move || {
        let depth = focus.with(|focus| focus.as_ref().map(|focus| focus.depth + 1));
        shown.with(|shown| {
            let shown: HashSet<&RowKey> = shown.iter().collect();
            rows.with(|rows| {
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
        rows.with(|rows| {
            rows.iter()
                .find(|row| Some(row.depth) == depth && row.id.is_none())
                .map(|row| row.label.clone())
        })
    });
    let grid = NodeRef::new();
    let roving = Roving {
        tiles,
        active: create_signal(None),
        focused: create_signal(None),
        grid,
        shape,
    };
    let stop = create_memo(move || {
        tiles.with(|tiles| {
            let held = |key: Option<RowKey>| key.filter(|key| tiles.contains(key));
            held(roving.active.get())
                .or_else(|| held(selected.get()))
                .or_else(|| tiles.first().cloned())
        })
    });
    let chosen = create_selector(move || selected.get());
    let stopped = create_selector(move || stop.get());
    let focused = create_selector(move || roving.focused.get());
    view! {
        <Scroll>
            <Frame padding=PADDING>
                <List spacing=Space::Sm>
                    <Show value={note}>|note: ReadSignal<String>|
                        <Text style=TextStyle::CAPTION @test_id={"file-tree.icons.note"}>
                            {note}
                        </Text>
                    </Show>
                    <List
                        @node_ref={&grid}
                        direction=Direction::Horizontal
                        wrap=true
                        align=Align::Start
                        spacing=TILE_SPACING
                    >
                        <ForEach value={tiles}>|key: RowKey| {
                            let row = tools.tree.row(key.clone());
                            view! {
                                <ListItem length={shape.width}>
                                    <Tile
                                        tools
                                        row
                                        key={key.clone()}
                                        shape
                                        roving
                                        selected={chosen.memo(Some(key.clone()))}
                                        stop={stopped.memo(Some(key.clone()))}
                                        focused={focused.memo(Some(key.clone()))}
                                        on_open
                                    />
                                </ListItem>
                            }
                        }</ForEach>
                    </List>
                </List>
            </Frame>
        </Scroll>
    }
}

/// Where the keyboard is in the grid.
#[derive(Clone, Copy)]
struct Roving {
    tiles: Memo<Vec<RowKey>>,
    /// The tile that holds the Tab stop since the keyboard was last on it.
    active: Signal<Option<RowKey>>,
    /// The tile that has the focus, or that the arrows moved it to.
    focused: Signal<Option<RowKey>>,
    grid: NodeRef,
    shape: Shape,
}

impl Roving {
    fn columns(&self) -> usize {
        let width = self
            .grid
            .try_get()
            .and_then(|grid| measure(grid).get_untracked())
            .map_or(0.0, |measured| measured.size.x);
        let spacing = TILE_SPACING.px();
        (((width + spacing) / (self.shape.width + spacing)).floor() as usize).max(1)
    }

    fn key(&self, key: &RowKey, press: KeyPress) -> bool {
        if press.modifiers.ctrl || press.modifiers.alt {
            return false;
        }
        let tiles = self.tiles.get_untracked();
        let Some(at) = tiles.iter().position(|tile| tile == key) else {
            return false;
        };
        let columns = self.columns();
        let last = tiles.len() - 1;
        let to = match press.key {
            Key::ArrowLeft => at.saturating_sub(1),
            Key::ArrowRight => (at + 1).min(last),
            Key::ArrowUp => at.checked_sub(columns).unwrap_or(at),
            Key::ArrowDown => (at + columns).min(last).max(at),
            Key::Home => 0,
            Key::End => last,
            _ => return false,
        };
        if press.pressed {
            self.active.set(Some(tiles[to].clone()));
            self.focused.set(Some(tiles[to].clone()));
        }
        true
    }
}

#[component]
fn Tile(
    tools: RowTools,
    row: Memo<Option<Row>>,
    key: RowKey,
    shape: Shape,
    roving: Roving,
    selected: Memo<bool>,
    stop: Memo<bool>,
    focused: Memo<bool>,
    on_open: Callback<RowKey>,
) -> NodeId {
    let renaming = tools.renaming;
    let editing = renaming.editing();
    let key_for = key.clone();
    let renamed = create_memo(move || editing.with(|editing| editing.as_ref() == Some(&key_for)));
    let label = create_memo(move || row.get().map(|row| row.label).unwrap_or_default());
    let menu = view! {
        <RowMenu tools key={key.clone()} />
    };
    let (items, menuless) = match menu {
        Some(menu) => (menu.items, false),
        None => (Children::from([]), true),
    };
    let accessibility = create_memo(move || {
        let mut node = Node::new(Role::ListItem);
        node.set_label(label.get());
        node.set_selected(selected.get());
        node
    });
    let (open_key, key_key, focus_key, edit_key) =
        (key.clone(), key.clone(), key.clone(), key.clone());
    let opened = move || on_open.call(open_key.clone());
    let pressed = move |press: KeyPress| {
        if press.key == Key::F2 && !press.modifiers.ctrl && !press.modifiers.alt {
            if press.pressed {
                renaming.start(edit_key.clone());
            }
            return true;
        }
        roving.key(&key_key, press)
    };
    let focused_now = move |focused: bool| {
        if focused {
            roving.active.set(Some(focus_key.clone()));
            roving.focused.set(Some(focus_key.clone()));
        } else if roving.focused.get_untracked().as_ref() == Some(&focus_key) {
            roving.focused.set(None);
        }
    };
    let named = row_test_id(&key);
    view! {
        <ContextMenu items disabled={menuless}>
            <Show value={renamed} fallback={move || {
                view! {
                    <unstyled::Button
                        label={label}
                        tab_stop={stop}
                        focused={focused}
                        accessibility={accessibility}
                        on_click={opened.clone()}
                        on_key={pressed.clone()}
                        on_focus_change={focused_now.clone()}
                        @test_id={format!("{named}.row")}
                    >|handle: unstyled::ButtonHandle| {
                        view! {
                            <TileFace editor={tools.editor} row shape selected handle />
                        }
                    }</unstyled::Button>
                }
            }}>
                <TileRename tools row key={key.clone()} shape />
            </Show>
        </ContextMenu>
    }
}

#[component]
fn TileFace(
    editor: Editor,
    row: Memo<Option<Row>>,
    shape: Shape,
    selected: Memo<bool>,
    handle: unstyled::ButtonHandle,
) -> NodeId {
    let fill = create_memo(move || match (selected.get(), handle.hovered.get()) {
        (true, _) => ColorRole::AccentSoft,
        (false, true) => ColorRole::Hover,
        (false, false) => ColorRole::None,
    });
    let label = create_memo(move || row.get().map(|row| row.label).unwrap_or_default());
    let muted = create_memo(move || {
        row.with(|row| {
            row.as_ref()
                .is_none_or(|row| row.automatic || row.marked_deleted)
        })
    });
    view! {
        <FocusRing focused={handle.focused} radius=Radius::Md>
            <Frame
                width={Size::Custom(shape.width)}
                height={Size::Custom(shape.height)}
                padding=TILE_PADDING
                radius=Radius::Md
                fill={fill}
            >
                <List align=Align::Center justify=Justify::Center spacing=Space::Xs>
                    <TilePicture row shape />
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
        </FocusRing>
    }
}

/// The block's preview where it has one (its thumbhash), else its icon in its color.
#[component]
fn TilePicture(row: Memo<Option<Row>>, shape: Shape) -> NodeId {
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
    view! {
        <Frame
            width={Size::Custom(shape.picture)}
            height={Size::Custom(shape.picture)}
            radius=Radius::Sm
            align={beui::Align2::CENTER}
        >
            <Show
                value={move || thumbhash.with(Option::is_some)}
                fallback={move || view! {
                    <Text size={shape.icon} color={color} align=TextAlign::Center>
                        <Icon glyph={glyph} />
                    </Text>
                }}
            >
                <Picture image=None thumbhash={thumbhash} fit=ImageFit::Cover radius=Radius::Sm />
            </Show>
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
        <Frame
            width={Size::Custom(shape.width)}
            height={Size::Custom(shape.height)}
            padding=TILE_PADDING
        >
            <List align=Align::Center justify=Justify::Center spacing=Space::Xs>
                <TilePicture row shape />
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
