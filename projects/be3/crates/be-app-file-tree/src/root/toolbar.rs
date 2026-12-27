use be_lib_stable_hash::HashSet;

use be_sdk_beui::Editor;
use be_sdk_beui::beui::icons::{
    ICON_ARROW_UP, ICON_BOXES, ICON_CHEVRON_DOWN, ICON_CIRCLE_USER_ROUND, ICON_FILE_PLUS_CORNER,
    ICON_REDO_2, ICON_UNDO_2,
};
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_sdk_beui::beui::{Key, KeyPhase, NodeId, TextAlign};
use beui::MainPointer;
use beui::Overflow;
use uuid::Uuid;

use super::arrange::{ArrangeItems, Arrangements, Display};
use super::history::History;
use super::rename::Renaming;
use super::rows::{RowKey, Tree as FileTree};
use super::ui::{Picker, add_to_section, row_test_id};
use super::zoom::{Focus, Zoom};
use beui::{Align, Direction};

const BAND_PADDING: Padding = Padding::symmetric(Space::Lg, Space::Md);
const SPACING: Space = Space::Sm;

#[derive(Clone, Copy)]
pub(crate) struct Adding {
    pub(crate) editor: Editor,
    pub(crate) tree: FileTree,
    pub(crate) zoom: Zoom,
    pub(crate) picker: Picker,
    pub(crate) renaming: Renaming,
    pub(crate) history: History,
    pub(crate) query: Signal<String>,
    pub(crate) arrangements: Arrangements,
}

#[component]
pub(crate) fn FilesToolbar(adding: Adding, shown: Prop<bool>) -> DynamicSegment<ListItem> {
    let Adding {
        editor,
        zoom,
        history,
        ..
    } = adding;
    let account = NodeRef::new();
    let focus = zoom.focus();
    view! {
        <KeepAlive>
            <Show value={shown}>
                <Kept>
                    <Frame fill=ColorRole::Surface fill_insets=true>
                        <List spacing=Space::None>
                            <Toolbar label="Files">||
                                <ListItem grow=1.0>
                                    <Frame padding=BAND_PADDING>
                                        <List spacing=SPACING>
                                            <List
                                                direction=Direction::Horizontal
                                                align=Align::Center
                                                spacing=SPACING
                                            >
                                                <ListItem grow=1.0>
                                                    <FilterField zoom query={adding.query} />
                                                </ListItem>
                                                <Steps history />
                                                <NewButton adding />
                                                <Button
                                                    icon_only=true
                                                    @node_ref={&account}
                                                    glyph=ICON_CIRCLE_USER_ROUND
                                                    label="Account and settings"
                                                    @test_id={"file-tree.host-menu"}
                                                    on_click={move || editor.show_host_menu(account)}
                                                />
                                            </List>
                                            <Show value={focus}>|focus: ReadSignal<Focus>|
                                                <Location
                                                    zoom
                                                    focus
                                                    arrangements={adding.arrangements}
                                                />
                                            </Show>
                                        </List>
                                    </Frame>
                                </ListItem>
                            </Toolbar>
                            <Separator />
                        </List>
                    </Frame>
                </Kept>
            </Show>
        </KeepAlive>
    }
}

/// Undo and Redo of what was done here, each shown while there is something for it to step, and only
/// where a finger is the main pointer: elsewhere there are keys, and a files pane too narrow to
/// give the filter less.
#[component]
fn Steps(history: History) -> Children<ListItem> {
    let pointer = use_main_pointer();
    let touch = create_memo(move || pointer.get() == MainPointer::Coarse);
    let undo = create_memo(move || touch.get() && history.can_undo.get());
    let redo = create_memo(move || touch.get() && history.can_redo.get());
    view! {
        <Show value={undo}>
            <Button
                icon_only=true
                glyph=ICON_UNDO_2
                label="Undo"
                @test_id={"file-tree.undo"}
                on_click={move || history.step(false)}
            />
        </Show>
        <Show value={redo}>
            <Button
                icon_only=true
                glyph=ICON_REDO_2
                label="Redo"
                @test_id={"file-tree.redo"}
                on_click={move || history.step(true)}
            />
        </Show>
    }
}

#[component]
fn FilterField(zoom: Zoom, query: Signal<String>) -> NodeId {
    let focus = zoom.focus();
    let field = NodeRef::new();
    on_key(
        KeyAt::Node(field),
        KeyPhase::Capture,
        KeyReveal::Focus,
        move |event| {
            let escaped = event
                .press()
                .is_some_and(|press| press.pressed && press.key == Key::Escape);
            let clears = escaped && !query.with_untracked(String::is_empty);
            if clears {
                query.set(String::new());
            }
            clears
        },
    );
    view! {
        <SearchField
            @node_ref={&field}
            placeholder={move || match focus.with(|focus| focus.as_ref().map(|focus| focus.row.label.clone())) {
                Some(label) => format!("Filter {label}"),
                None => "Filter files".to_owned(),
            }}
            @test_id={"file-tree.filter"}
        />
    }
}

#[component]
fn NewButton(adding: Adding) -> NodeId {
    let Adding {
        editor,
        tree,
        zoom,
        picker,
        renaming,
        history,
        query,
        ..
    } = adding;
    let (here, menu_button) = (NodeRef::new(), NodeRef::new());
    let focus = zoom.focus();
    // A guest makes nothing here (projects/be3/decisions/a_guest_makes_only_its_own_shell.md).
    let role = editor.watch::<be_sdk_beui::RoleWatch>();
    let maker = create_memo(move || role.get() != Some(be_sdk_beui::AccountRole::Guest));
    let addable = create_memo(move || {
        focus.with(|focus| {
            focus
                .as_ref()
                .and_then(|focus| focus.row.id.filter(|_| focus.row.can_add))
        })
    });
    // The sections' rows alone: another row's change runs it not.
    let outline = tree.outline();
    let workspaces = create_memo(move || {
        let sections: Vec<RowKey> = outline.with(|outline| {
            outline
                .iter()
                .filter(|row| row.depth == 0 && row.id.is_some())
                .map(|row| row.key.clone())
                .collect()
        });
        sections
            .iter()
            .filter_map(|key| tree.find(key))
            .filter(|row| row.is_workspace() && row.can_add && !row.deleted)
            .filter_map(|row| row.id)
            .collect::<Vec<_>>()
    });
    let add_into = move |id: Uuid| {
        query.set(String::new());
        let key = untrack(|| {
            let key = outline.with(|outline| {
                outline
                    .iter()
                    .find(|row| row.id == Some(id) && row.depth == 0)
                    .map(|row| row.key.clone())
            })?;
            let row = tree.find(&key)?;
            Some((key, row.expandable && !row.expanded))
        });
        if let Some((key, true)) = key {
            tree.toggle(&key, false);
        }
        editor.cancel_pick();
        add_to_section(editor, picker, id, menu_button);
    };
    let add_here = move |id: Uuid| {
        query.set(String::new());
        picker.open(
            editor,
            id,
            [id].into_iter().collect::<HashSet<Uuid>>(),
            here,
        );
    };
    let menu_open = create_signal(false);
    let opening = Binding::new(menu_open, move |open: bool| {
        menu_open.set(open);
        if open {
            editor.cancel_pick();
        }
    });
    let new_workspace = move || {
        query.set(String::new());
        super::ui::new_workspace(editor, renaming, history);
    };
    let menu = move || {
        view! {
            <Button
                @node_ref={&menu_button}
                label="New"
                icon_only=true
                disabled={move || focus.with(Option::is_some)}
                open={opening}
                @test_id={"file-tree.new"}
                leading={view! {
                    <List direction=Direction::Horizontal align=Align::Center spacing=Space::Xs2>
                        <Text align=TextAlign::Center>
                            <Icon glyph=ICON_FILE_PLUS_CORNER />
                        </Text>
                        <Text size=TextSize::Xs color=TextColor::Muted align=TextAlign::Center>
                            <Icon glyph=ICON_CHEVRON_DOWN />
                        </Text>
                    </List>
                }}
                menu={view! {
                    <ForEach value={workspaces}>|id: Uuid| {
                        let row = tree.row(move || RowKey::Block(vec![id]));
                        view! {
                            <MenuItem
                                label={move || {
                                    format!("New in {}…", row.get().map(|row| row.label).unwrap_or_default())
                                }}
                                glyph=ICON_FILE_PLUS_CORNER
                                @test_id={format!("file-tree.new-in.{id}")}
                                on_click={move || add_into(id)}
                            />
                        }
                    }</ForEach>
                    <MenuItem
                        label="New workspace"
                        glyph=ICON_BOXES
                        separated=true
                        @test_id={"file-tree.new-workspace".to_owned()}
                        on_click={new_workspace}
                    />
                }}
            />
        }
    };
    view! {
        <Show
            value={maker}
            fallback={|| view! {
                <Frame />
            }}
        >
            <List direction=Direction::Horizontal align=Align::Center spacing=Space::None>
                <Show value={addable} fallback={menu}>|id: ReadSignal<Uuid>|
                    <Button
                        @node_ref={&here}
                        glyph=ICON_FILE_PLUS_CORNER
                        label="New"
                        role=ButtonRole::Primary
                        @test_id={"file-tree.new"}
                        on_click={move || add_here(id.get_untracked())}
                    />
                </Show>
            </List>
        </Show>
    }
}

#[component]
fn Location(zoom: Zoom, focus: ReadSignal<Focus>, arrangements: Arrangements) -> NodeId {
    let name = create_memo(move || focus.with(|focus| focus.row.label.clone()));
    let id = create_memo(move || focus.with(|focus| focus.row.id));
    view! {
        <List direction=Direction::Horizontal align=Align::Center spacing=SPACING>
            <Button
                icon_only=true
                @test_id={"file-tree.back"}
                glyph=ICON_ARROW_UP
                label="Up one level"
                on_click={move || zoom.up()}
            />
            <ForEach
                value={move || focus.with(|focus| focus.trail.clone())}
                key={|(key, _): &(RowKey, String)| key.clone()}
            >|crumb: ReadSignal<(RowKey, String)>| {
                let key = crumb.with_untracked(|(key, _)| key.clone());
                let label = create_memo(move || crumb.with(|(_, label)| label.clone()));
                let named = format!("{}.crumb", row_test_id(&key));
                view! {
                    <Crumb
                        label={label}
                        named={named}
                        on_click={move || zoom.out_to(key.clone())}
                    />
                    <Text color=TextColor::Muted>"/"</Text>
                }
            }</ForEach>
            <ListItem shrink=1.0>
                <Text weight=Weight::Bold overflow=Overflow::Ellipsis @test_id={"file-tree.here"}>
                    {name}
                </Text>
            </ListItem>
            <Spacer />
            <Show value={move || id.with(Option::is_some)}>
                <ViewButton arrangements id />
            </Show>
        </List>
    }
}

#[component]
fn Crumb(label: Memo<String>, named: String, on_click: Callback<()>) -> NodeId {
    view! {
        <Pressable
            label={label}
            radius=Radius::Xs
            on_click={on_click}
            @test_id={named}
        >|handle: ButtonHandle|
            <CrumbFace handle />
        </Pressable>
    }
}

#[component]
fn CrumbFace(handle: ButtonHandle) -> NodeId {
    let ButtonHandle {
        hovered,
        focused,
        label,
        ..
    } = handle;
    let underlined = create_memo(move || hovered.get() || focused.get());
    view! {
        <Text color=TextColor::Muted underline={underlined} overflow=Overflow::Ellipsis>
            {label}
        </Text>
    }
}

/// How the block zoomed into lists its children, chosen from a menu whose button shows the
/// display it has.
#[component]
fn ViewButton(arrangements: Arrangements, id: Memo<Option<Uuid>>) -> NodeId {
    let glyph = create_memo(move || {
        let display = id.get().map(|id| arrangements.of(id).display);
        Some(display.unwrap_or_default().glyph())
    });
    view! {
        <Button
            label="View"
            icon_only=true
            glyph={glyph}
            @test_id={"file-tree.view"}
            menu={view! {
                <ArrangeItems arrangements id on_display={|_: Display| {}} />
            }}
        />
    }
}
