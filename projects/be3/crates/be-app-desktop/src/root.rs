pub(crate) mod bar;
pub(crate) mod calendar;
mod clock;
mod ending;
mod launcher;
mod layouts;
pub(crate) mod media;
mod notifications;
pub(crate) mod osd;
mod picker;
mod power;
mod programs_panel;
mod rotate;
mod sessions;
mod status;
mod tray;
mod volume;
mod wifi;
mod windows;

use be_sdk_beui::LiveExt;
use be_sdk_beui::beui::dock::{DockNode, DockPane, DockWindow, DockWindowOpening, Docking, TabId};
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_sdk_beui::beui::{NodeId, Vec2, vec2};
use be_sdk_beui::desktop::Desktop;
use be_sdk_beui::{Editor, EditorExt, Loaded};
use be_sdk_beui::{HostPanel, HostWindowId};
use be_sdk_shell::{
    BlockTab, LiftedOpen, LiftedTab, PanelWindow, ProgramWindow, UnshownWindows, WindowDialog,
    Workspace, WorkspaceDialogs,
};

use bar::{Shell, ShellBar};
use media::MediaKeys;
use notifications::{DesktopNotifications, DesktopToasts};
use programs_panel::{ProgramsPanel, ProgramsPanelKey, ProgramsPanelOverlay};
use windows::DeskWindows;

const WINDOW_SIZE: Vec2 = vec2(960.0, 640.0);

pub struct DesktopRoot;

#[component]
impl be_sdk_beui::BeuiRoot for DesktopRoot {
    #[component]
    fn View(editor: Editor) -> Root {
        view! {
            <Root>
                <DesktopShell editor={editor} />
            </Root>
        }
    }
}

/// What the desktop shows over the windows of a display but the first.
#[component]
fn DisplayBody(shell: Shell, osd: media::Osd, display: u32) -> NodeId {
    let launches = shell.programs_panel.launches();
    let area = shell.area(display);
    view! {
        <Frame>
            <List spacing=Space::None>
                <media::LevelDisplay osd area display />
                <Show value={launches}>
                    <ProgramsPanelKey shell />
                </Show>
                <ProgramsPanelOverlay shell display area />
            </List>
        </Frame>
    }
}

#[component]
fn DesktopShell(editor: Editor) -> NodeId {
    let workspace = Workspace::new(editor);
    view! {
        <Loaded label="Loading the desktop">|| {
            workspace.hold_for_saved_layout();
            view! {
                <Container>|_|
                    <DesktopBody workspace />
                </Container>
            }
        }</Loaded>
    }
}

#[component]
fn DesktopBody(workspace: Workspace) -> NodeId {
    let surface = NodeRef::new();
    workspace.editor().frame(&surface);
    let layout = workspace.layout();
    let program_windows = workspace.program_tabs();
    let windows = DeskWindows::new(workspace);
    let block_windows = workspace.block_tabs();
    let lifted = workspace.lifted_tab();
    ending::keep_windows_through_ending(workspace);
    let dialog_windows = workspace.dialogs();
    let panels = workspace.panels();
    let editor = workspace.editor();
    let programs_panel = ProgramsPanel::new(workspace);
    let launches = programs_panel.launches();
    let keyed = create_memo(move || Desktop::of(workspace.editor()).media().get().is_some());
    let notifications = DesktopNotifications::new(editor);
    let status = create_memo(move || {
        let bar = ShellBar::STATUS.tab();
        let shown = layout.bar_display(&bar) == Some(0) && !layout.is_bar_hidden(&bar);
        layout.bar_placement(&bar).filter(|_| shown)
    });
    let corner = create_memo(move || bar::toast_corner(status.get()));
    let osd = media::Osd::new(editor);
    let layouts = layouts::Layouts::new(editor);
    let several_layouts = layouts.several;
    let shell = Shell::new(workspace, notifications, programs_panel, windows, layouts);
    let area = shell.area(0);
    let bars = shell.bars;
    editor.show_on_displays(RenderFn::new(move |display: u32| {
        view! {
            <Container>|_|
                <DisplayBody shell osd display />
            </Container>
        }
    }));
    // Keeps what the dock adds to its menu, its bars, out of the editor's: a session has none of its
    // own, so that would be behind each window's tab.
    menu_scope();
    let toasts = create_memo(move || shell.clear_of_status(status.get(), area.get()));
    view! {
        <Frame @node_ref={&surface}>
            <List spacing=Space::None>
                <ListItem grow=1.0>
                    <Docking layout>
                        <DockPane
                            id={"desktop".to_owned()}
                            hide_empty_bar=true
                            empty={move || view! {
                                <Frame />
                            }}
                        ></DockPane>
                        <ForEach value={block_windows}>|tab: TabId|
                            <BlockWindow workspace tab />
                        </ForEach>
                        <ForEach value={lifted}>|lifted: LiftedOpen|
                            <LiftedTab workspace lifted />
                        </ForEach>
                        <ForEach value={program_windows}>|tab: TabId|
                            <ProgramWindow workspace tab may_hide=true />
                        </ForEach>
                        <ForEach
                            value={dialog_windows}
                        >|(window, parent): (HostWindowId, HostWindowId)|
                            <WindowDialog workspace window parent />
                        </ForEach>
                        <ForEach value={panels}>|panel: HostPanel|
                            <PanelWindow workspace panel />
                        </ForEach>
                        <ForEach value={bars}>|bar: ShellBar|
                            <bar::ShellDockBar shell bar />
                        </ForEach>
                    </Docking>
                </ListItem>
                <WorkspaceDialogs workspace />
                <UnshownWindows workspace />
                <Show value={keyed}>
                    <MediaKeys editor osd />
                </Show>
                <Show value={several_layouts}>
                    <layouts::LayoutKey layouts />
                </Show>
                <media::LevelDisplay osd area display=0 />
                <Show value={launches}>
                    <ProgramsPanelKey shell />
                </Show>
                <ProgramsPanelOverlay shell display=0 area />
                <DesktopToasts notifications area={toasts} corner />
                <ending::EndingToast workspace area />
            </List>
        </Frame>
    }
}

#[component]
fn BlockWindow(workspace: Workspace, tab: TabId) -> DockNode {
    let key = format!("block.{}", tab.value());
    view! {
        <DockWindow id={key.clone()} opens={DockWindowOpening::Sized(WINDOW_SIZE)}>
            <DockPane id={key}>
                <BlockTab workspace tab may_hide=true />
            </DockPane>
        </DockWindow>
    }
}
