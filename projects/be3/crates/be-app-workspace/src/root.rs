use be_sdk_beui::be_block_content::EditorViewContent;
use be_wasm_schema::Schema;

use be_sdk_beui::be_block::FILES_EDITOR;
use be_sdk_beui::be_block_content::{BlockContent, ViewRef, ViewStateKind};
use be_sdk_beui::beui::NodeId;
use be_sdk_beui::beui::dock::{
    DockEntry, DockId, DockMode, DockPane, DockSplit, DockTab, Docking, SplitSize, TabId, dock_menu,
};
use be_sdk_beui::beui::icons::{
    ICON_FILE_PLUS_CORNER, ICON_FOLDER, ICON_ROTATE_CCW_CLOCK, ICON_SEARCH,
};
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_sdk_beui::{
    ChildBlock, ChildBlockHandle, ChildMode, ChildTarget, Editor, EditorExt, HostPanel,
    HostWindowId, Loaded, TopBar,
};
use be_sdk_shell::{
    BlockTab, ClosedTab, FilesTab, LiftedOpen, LiftedTab, MY_FILES_TAB, PanelStatus, PanelWindow, ProgramTab,
    ProgramWindow, UnshownWindows, WindowDialog, Workspace, WorkspaceDialogs,
};
use beui::{Align, Direction, Key, KeyAt, Overflow};
use uuid::Uuid;

use crate::phone::{DetailsSheet, PhoneSheet};
use crate::revisions::{HistoryTab, RevisionHistory, RevisionPreviewBar};

const FILES_TITLE: &str = "Files";
pub(crate) const FILES: TabId = TabId::new(1);
/// The view block of the files pane, kept so the pane reopens as it was left.
#[derive(PartialEq, Schema)]
#[schema(unfrozen)]
pub(crate) struct FilesView(ViewRef);

impl ViewStateKind for FilesView {
    const ID: Uuid = Uuid::from_u128(0x776f_726b_7370_6163_652d_6669_6c65_0001);
}
pub(crate) const FILES_WIDTH: f32 = 260.0;

pub struct WorkspaceUiRoot;

#[component]
impl be_sdk_beui::BeuiRoot for WorkspaceUiRoot {
    #[component]
    fn View(editor: Editor) -> Root {
        view! {
            <Root>
                <WorkspaceShell editor={editor} />
            </Root>
        }
    }
}

#[component]
fn WorkspaceShell(editor: Editor) -> NodeId {
    let workspace = Workspace::new(editor);
    workspace.set_files(FilesTab {
        tab: FILES,
        title: FILES_TITLE,
        icon: ICON_FOLDER,
        editor: FILES_EDITOR,
    });
    let history = RevisionHistory::new(workspace);
    let shell = Shell {
        workspace,
        history,
        sheet: create_signal(PhoneSheet::Closed),
        files: create_signal(None),
    };
    create_effect(move || shell.open_files());
    let asked = workspace.history_request();
    create_effect(move || {
        if let Some((tab, request)) = asked.get() {
            untrack(|| shell.show_history(tab, request));
        }
    });
    view! {
        <Loaded label="Loading the workspace">|| {
            workspace.hold_for_saved_layout();
            view! {
                <Container>|_|
                    <WorkspaceBody shell />
                </Container>
            }
        }</Loaded>
    }
}

#[derive(Clone, Copy)]
struct Shell {
    workspace: Workspace,
    history: RevisionHistory,
    sheet: Signal<PhoneSheet>,
    files: Signal<Option<Uuid>>,
}

impl Shell {
    /// Shows the version history of the block `tab` shows, at a commit when the request names one,
    /// as the frame's "Can't undo past here" asks.
    fn show_history(self, tab: TabId, request: be_sdk_beui::HistoryRequest) {
        self.history.open(tab);
        if let Some(commit) = request.commit {
            self.history.show_at(request.block_id, commit);
        }
    }

    fn open_files(self) {
        if !self.workspace.ready().get() {
            return;
        }
        let editor = self.workspace.editor();
        let kept = editor.view_state::<FilesView>();
        let saved = match kept.get() {
            Ok(saved) => saved.and_then(|saved| saved.0.block()),
            Err(Pending::Loading) => return,
            Err(Pending::Failed(_)) => None,
        };
        untrack(|| {
            if self.files.get().is_some() {
                return;
            }
            let files = saved.or_else(|| {
                let made = self.workspace.create_view(FILES_EDITOR, None)?;
                kept.set(Some(FilesView(ViewRef::new(made))));
                Some(made)
            });
            self.files.set(files);
            if let Some(files) = files {
                self.workspace.set_files_view(files);
            }
        });
    }

    fn set_phone(self, phone: bool) {
        self.sheet.set(PhoneSheet::Closed);
        self.workspace.set_phone(phone);
    }
}

#[component]
fn WorkspaceBody(shell: Shell) -> NodeId {
    let workspace = shell.workspace;
    let history = shell.history;
    let layout = workspace.layout();
    let mode = layout.mode();
    create_effect_on(
        move || mode.get() == DockMode::Stacked,
        move |&stacked, was| {
            if was.copied().unwrap_or(false) != stacked {
                shell.set_phone(stacked);
            }
        },
    );
    let surface = NodeRef::new();
    workspace.editor().frame(&surface);
    workspace_actions(shell);
    let block_tabs = workspace.block_tabs();
    let top_windows = workspace.program_tabs();
    let opens = opens_windows();
    let tabbed = create_memo(move || match opens.get() {
        true => Vec::new(),
        false => top_windows.get(),
    });
    let floating = create_memo(move || match opens.get() {
        true => top_windows.get(),
        false => Vec::new(),
    });
    let dialog_windows = workspace.dialogs();
    let panels = workspace.panels();
    let closed = workspace.closed_tabs();
    let lifted = workspace.lifted_tab();
    let histories = create_memo(move || Vec::from_iter(history.open_of()));
    view! {
        <Frame @node_ref={&surface}>
            <List spacing=Space::None>
                <ListItem grow=1.0>
                    <Docking layout>
                        <DockSplit id="workspace" size={SplitSize::First(FILES_WIDTH)}>
                            <DockPane
                                id="files"
                                locked=true
                                first_page_of={DockId::of(&MY_FILES_TAB)}
                            >
                                <DockTab id=FILES title=FILES_TITLE icon=ICON_FOLDER>
                                    <FilesPanel workspace files={shell.files} mode />
                                </DockTab>
                            </DockPane>
                            <DockPane id="editors" locked=true>
                                <ForEach value={block_tabs}>|tab: TabId|
                                    <WorkspaceBlockTab shell tab />
                                </ForEach>
                                <ForEach value={histories}>|of: TabId|
                                    <HistoryTab history of />
                                </ForEach>
                                <ForEach value={tabbed}>|tab: TabId|
                                    <ProgramTab workspace tab />
                                </ForEach>
                            </DockPane>
                        </DockSplit>
                        <ForEach value={closed}>|view: Uuid|
                            <ClosedTab workspace view />
                        </ForEach>
                        <ForEach value={lifted}>|lifted: LiftedOpen|
                            <LiftedTab workspace lifted />
                        </ForEach>
                        <ForEach value={panels}>|panel: HostPanel|
                            <PanelWindow workspace panel />
                        </ForEach>
                        <ForEach value={floating}>|tab: TabId|
                            <ProgramWindow workspace tab />
                        </ForEach>
                        <ForEach
                            value={dialog_windows}
                        >|(window, parent): (HostWindowId, HostWindowId)|
                            <WindowDialog workspace window parent />
                        </ForEach>
                    </Docking>
                </ListItem>
                <WorkspaceDialogs workspace />
                <DetailsSheet workspace sheet={shell.sheet} />
                <UnshownWindows workspace />
            </List>
        </Frame>
    }
}

/// What the workspace offers the host's palette and its keys. Going to a file is offered from its
/// documents too, but not over a dialog or sheet of its own, which would stay over what it opens;
/// the tab keys are the dock's.
fn workspace_actions(shell: Shell) {
    let Shell {
        workspace, sheet, ..
    } = shell;
    Action::new("workspace.go-to", "Go to a file", move || {
        workspace.go_to(None)
    })
    .glyph(ICON_SEARCH)
    .shortcut(Chord::ctrl(Key::K))
    .at(KeyAt::Window)
    .capture()
    .enabled(move || !workspace.in_dialog() && sheet.get() == PhoneSheet::Closed)
    .register();
    Action::new("workspace.reopen-tab", "Reopen closed tab", move || {
        workspace.reopen_closed()
    })
    .glyph(ICON_ROTATE_CCW_CLOCK)
    .shortcut(Chord::ctrl(Key::T).shift())
    .at(KeyAt::Window)
    .capture()
    .enabled(move || {
        workspace.has_closed() && !workspace.in_dialog() && sheet.get() == PhoneSheet::Closed
    })
    .register();
    Action::new("workspace.files", "Show files", move || {
        workspace.show_files()
    })
    .glyph(ICON_FOLDER)
    .register();
    Action::new("workspace.new-file", "New file", move || {
        workspace.new_file()
    })
    .glyph(ICON_FILE_PLUS_CORNER)
    .register();
}

#[component]
fn WorkspaceBlockTab(shell: Shell, tab: TabId) -> DockEntry {
    let Shell {
        workspace,
        history,
        sheet,
        ..
    } = shell;
    let preview = create_memo(move || history.preview_for(workspace.tab(tab)));
    view! {
        <BlockTab
            workspace
            tab
            bar={move || view! {
                <RevisionPreviewBar history tab workspace />
            }}
            preview
            on_details={move || sheet.set(PhoneSheet::Details(tab))}
            on_history={move || history.open(tab)}
        />
    }
}

/// The files, below a row with what is done in them, but where the bar of the dock's one page has it.
#[component]
fn FilesPanel(
    workspace: Workspace,
    files: Signal<Option<Uuid>>,
    mode: ReadSignal<DockMode>,
) -> NodeId {
    let menu = create_signal(Vec::<MenuNode>::new());
    let target = create_memo(move || {
        files.get().map(|id| {
            ChildTarget::new(id, EditorViewContent::CONTENT_TYPE)
                .edited_with(Some(FILES_EDITOR))
                .viewed_by(id)
        })
    });
    let editor = workspace.editor();
    view! {
        <List spacing=Space::None>
            <Show value={move || mode.get() == DockMode::Tiled}>
                <FilesHead menu={menu.read_only()} />
            </Show>
            <ListItem grow=1.0>
                <ChildBlock
                    editor={editor}
                    block={target}
                    mode=ChildMode::Live
                    own_frame=true
                    top_bar=TopBar::Hidden
                    @test_id={"workspace.files"}
                >|handle: ChildBlockHandle| {
                    workspace.follow_child(FILES, handle.state);
                    dock_menu(handle.menu);
                    let own = handle.menu;
                    create_effect(move || menu.set(own.get()));
                    view! {
                        <PanelStatus editor state={handle.state} loading="Loading the files" />
                    }
                }</ChildBlock>
            </ListItem>
        </List>
    }
}

#[component]
fn FilesHead(menu: ReadSignal<Vec<MenuNode>>) -> NodeId {
    view! {
        <Frame height={button::title_row()} padding={Padding::horizontal(Space::Md).right(Space::None)}>
            <List direction=Direction::Horizontal align=Align::Center spacing=Space::None>
                <ListItem grow=1.0>
                    <Text style=TextStyle::HEADING overflow=Overflow::Ellipsis>{FILES_TITLE}</Text>
                </ListItem>
                <Toolbar
                    label="Files tools"
                    actions={menu}
                    room=ToolbarRoom::Narrow
                    test_prefix="workspace.files"
                />
            </List>
        </Frame>
    }
}
