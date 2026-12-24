use be_sdk_beui::beui::dock::TabId;
use be_sdk_beui::beui::icons::{
    ICON_BOXES, ICON_LAYOUT_GRID, ICON_MENU, ICON_PANEL_BOTTOM_OPEN, ICON_PLUS,
};
use be_sdk_beui::beui::native::last_pointer;
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_sdk_beui::beui::window_origin;
use be_sdk_beui::beui::{Key, NodeId, Rect};
use be_sdk_beui::{Editor, PickAnchor};
use be_sdk_shell::Workspace;
use beui::KeyAt;
use uuid::Uuid;

use super::bar::Shell;
use super::launcher::{ProgramSearch, Programs};
use super::popup::BarPopup;
use super::sessions::Sessions;

const PANEL_WIDTH: Size = Size::Custom(400.0);
const SECTION_SPACING: Space = Space::Md;
const ROW_SPACING: Space = Space::Xs2;

/// Where the panel is open: at a bar's button, or over a display that has none.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Opened {
    At(TabId),
    Over(u32),
}

#[derive(Clone, Copy)]
pub(crate) struct ProgramsPanel {
    editor: Editor,
    workspace: Workspace,
    programs: Programs,
    sessions: Sessions,
    open: Signal<Option<Opened>>,
    /// The bars whose buttons show, and the display each is on.
    buttons: Signal<Vec<(TabId, u32)>>,
}

impl ProgramsPanel {
    pub(crate) fn new(workspace: Workspace) -> Self {
        let editor = workspace.editor();
        Self {
            editor,
            workspace,
            programs: Programs::new(editor),
            sessions: Sessions::new(workspace),
            open: create_signal(None),
            buttons: create_signal(Vec::new()),
        }
    }

    pub(crate) fn launches(&self) -> Memo<bool> {
        self.programs.offered
    }

    fn show(&self, at: Option<Opened>) {
        if at.is_some() && self.open.get_untracked() != at {
            self.programs.opened();
        }
        self.open.set(at);
    }

    fn toggle(&self, at: impl FnOnce() -> Opened) {
        match self.open.get_untracked() {
            Some(_) => self.show(None),
            None => self.show(Some(at())),
        }
    }

    fn close(&self, at: Opened) {
        if self.open.get_untracked() == Some(at) {
            self.show(None);
        }
    }

    fn shown_at(&self, at: Opened) -> Binding<bool> {
        let programs_panel = *self;
        let open = self.open;
        Binding::new(
            create_memo(move || open.get() == Some(at)),
            move |shown: bool| match shown {
                true => programs_panel.show(Some(at)),
                false => programs_panel.close(at),
            },
        )
    }
}

#[component]
pub(crate) fn ProgramsPanelKey(shell: Shell) -> NodeId {
    let programs_panel = shell.programs_panel;
    let windows = shell.windows;
    let layout = shell.workspace.layout();
    let pointed = move || {
        // Whoever shows the desktop hears the pointer over what is not the desktop's own: its
        // windows and their tabs. A desktop shown on its own hears it itself.
        if let Some(display) = layout.pointed_display() {
            return display;
        }
        let pointer = last_pointer().and_then(|sample| {
            let at = window_origin(sample.window)? + sample.pos.to_vec2();
            let displays = windows.displays();
            let at = displays.iter().position(|display| display.contains(at));
            at.map(|display| display as u32)
        });
        pointer.or_else(|| windows.focused_display()).unwrap_or(0)
    };
    // At the display's own bar, else at another that was moved there.
    let at = move || {
        let display = pointed();
        let bar = programs_panel.buttons.with(|buttons| {
            let there = buttons.iter().filter(|(_, on)| *on == display);
            let bar = there.min_by_key(|(bar, _)| !shell.is_home(*bar, display));
            bar.map(|(bar, _)| *bar)
        });
        bar.map_or(Opened::Over(display), Opened::At)
    };
    Action::new("desktop.apps.toggle", "Apps", move || {
        programs_panel.toggle(|| untrack(at))
    })
    .glyph(ICON_LAYOUT_GRID)
    .shortcut(Chord::tap(Key::Logo))
    .at(KeyAt::Window)
    .capture()
    .register();
    view! {
        <Frame />
    }
}

#[component]
pub(crate) fn ProgramsPanelButton(shell: Shell, bar: TabId, display: u32) -> NodeId {
    let programs_panel = shell.programs_panel;
    programs_panel
        .buttons
        .update(|buttons| buttons.push((bar, display)));
    let opened = Opened::At(bar);
    on_cleanup(move || {
        if !programs_panel.buttons.is_alive() {
            return;
        }
        let shown = (bar, display);
        programs_panel
            .buttons
            .update(|buttons| buttons.retain(|held| *held != shown));
        programs_panel.close(opened);
    });
    let button = NodeRef::new();
    view! {
        <BarPopup
            @node_ref={&button}
            label="Apps"
            glyph={Some(ICON_LAYOUT_GRID)}
            icon_only=true
            width=PANEL_WIDTH
            open={programs_panel.shown_at(opened)}
            @test_id={"desktop.apps"}
        >|handle: PopupHandle|
            <ProgramsPanelContent
                shell
                display
                shown={handle.open}
                close={handle.close}
                menu={PickAnchor::Node(button)}
            />
        </BarPopup>
    }
}

#[component]
pub(crate) fn ProgramsPanelOverlay(shell: Shell, display: u32, area: Memo<Rect>) -> NodeId {
    let programs_panel = shell.programs_panel;
    let close = Callback::new(move |()| programs_panel.close(Opened::Over(display)));
    let shown = programs_panel.shown_at(Opened::Over(display));
    // With its display unplugged, say.
    on_cleanup(move || {
        if programs_panel.open.is_alive() {
            programs_panel.close(Opened::Over(display));
        }
    });
    view! {
        <PopoverPopup
            label="Apps"
            over={move || OverlayAnchor::Rect(area.get())}
            max_width=PANEL_WIDTH
            open={shown}
        >|popup: PopupHandle|
            <ProgramsPanelContent
                shell
                display
                shown={popup.open}
                close
                menu={PickAnchor::Centre}
            />
        </PopoverPopup>
    }
}

#[component]
fn ProgramsPanelContent(
    shell: Shell,
    display: u32,
    shown: Memo<bool>,
    close: Callback<()>,
    menu: PickAnchor,
) -> NodeId {
    let programs_panel = shell.programs_panel;
    let launches = programs_panel.programs.offered;
    let editor = programs_panel.editor;
    let layout = shell.workspace.layout();
    let bars = create_memo(move || shell.bars_on(display));
    let hidden =
        create_memo(move || bars.with(|bars| bars.iter().any(|bar| layout.is_bar_hidden(bar))));
    let show_bars = move || {
        close.call(());
        for bar in bars.get_untracked() {
            layout.show_bar(&bar);
        }
    };
    let open_menu = move || {
        close.call(());
        editor.show_host_menu(menu);
    };
    view! {
        <List spacing=SECTION_SPACING @test_id={"desktop.apps.panel"}>
            <Show value={launches}>
                <ProgramSearch programs={programs_panel.programs} focused={shown} close />
            </Show>
            <SessionRows programs_panel close />
            <Separator />
            <Show value={hidden}>
                <ActionRow
                    @test_id={"desktop.apps.bars"}
                    label="Show this display's bars"
                    glyph={Some(ICON_PANEL_BOTTOM_OPEN)}
                    on_click={show_bars}
                />
            </Show>
            <ActionRow
                @test_id={"desktop.apps.menu"}
                label="Menu"
                glyph={Some(ICON_MENU)}
                trailing=RowTrailing::Chevron
                on_click={open_menu}
            />
        </List>
    }
}

#[component]
fn SessionRows(programs_panel: ProgramsPanel, close: Callback<()>) -> NodeId {
    let sessions = programs_panel.sessions;
    let listed = sessions.listed;
    let keys = create_memo(move || {
        listed.with(|sessions| {
            sessions
                .iter()
                .map(|session| session.block)
                .collect::<Vec<_>>()
        })
    });
    let settings = sessions.settings;
    let unready = create_memo(move || settings.get().is_none());
    let create = move || {
        close.call(());
        sessions.create();
    };
    view! {
        <List spacing=ROW_SPACING>
            <Text style=TextStyle::CAPTION>"Sessions"</Text>
            <ForEach value={keys}>|block: Uuid|
                <SessionRow programs_panel block close />
            </ForEach>
            <ActionRow
                @test_id={"desktop.apps.sessions.new"}
                label="New session"
                detail={move || match unready.get() {
                    true => "Needs this workspace's settings block".to_owned(),
                    false => String::new(),
                }}
                glyph={Some(ICON_PLUS)}
                disabled={unready}
                on_click={create}
            />
        </List>
    }
}

#[component]
fn SessionRow(programs_panel: ProgramsPanel, block: Uuid, close: Callback<()>) -> NodeId {
    let listed = programs_panel.sessions.listed;
    let workspace = programs_panel.workspace;
    let label = create_memo(move || {
        listed.with(|sessions| {
            sessions
                .iter()
                .find(|session| session.block == block)
                .map(|session| session.name.clone())
                .unwrap_or_default()
        })
    });
    let detail = create_memo(
        move || match (workspace.shows(block), workspace.holds(block)) {
            (true, _) => "Open".to_owned(),
            (false, true) => "Hidden".to_owned(),
            (false, false) => String::new(),
        },
    );
    let choose = move || {
        close.call(());
        programs_panel.sessions.open(block);
    };
    view! {
        <ActionRow
            @test_id={format!("desktop.apps.sessions.{block}")}
            label
            detail
            glyph={Some(ICON_BOXES)}
            on_click={choose}
        />
    }
}
