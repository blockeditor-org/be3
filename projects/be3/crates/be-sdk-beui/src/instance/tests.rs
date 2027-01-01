use super::*;
use crate::testing::Host;
use be_sdk::App;
use be_sdk::editor_session::EditorSession;
use be_sdk_api::{
    EditorContext, EditorInstanceId, FrameSpec, OpenBlock, OpeningKind, ParentView, Rect, ScreenId,
    ScreenPlacement, ScreenRequest, TopBar, View, ViewId, ViewPlacement, ViewportMetrics,
};
use uuid::Uuid;

mod a_bar_declared_again_after_it_went_while_the_host_showed_it_is_the_docks_own;
mod a_bar_lent_to_the_host_is_declared_with_its_size_at_once;
mod a_childs_tab_moved_in_its_tree_keeps_the_body_the_root_placed;
mod a_closed_editor_is_there_for_as_long_as_its_view_is;
mod a_docked_editor_builds_a_tab_body_only_where_the_host_shows_it_and_keeps_it;
mod a_docked_editor_declares_its_dock_and_draws_no_tab_body_in_its_frame;
mod a_docked_editor_follows_the_roots_focus_and_closes_what_it_closes;
mod a_docked_editor_that_takes_its_dock_away_goes_on_drawing;
mod a_docked_editors_bar_declares_its_size_and_asks_the_root_to_place_and_move_it;
mod a_docked_editors_bar_is_laid_out_turned_once_its_view_is;
mod a_docked_editors_bar_says_nothing_of_the_keyboard;
mod a_docked_editors_nested_dock_and_dialog_join_its_declaration;
mod a_docked_editors_own_dock_bar_crosses_with_no_owner;
mod a_docked_editors_palette_opens_over_the_tab_whose_menu_asked;
mod a_docked_editors_popover_is_an_anchored_view_of_its_tab;
mod a_nested_docks_own_bar_is_declared_with_the_tab_its_group_shows;
mod a_page_left_loading_leaves_the_view_of_another_done;
mod a_preview_waits_for_the_content_of_every_block_it_reads;
mod a_preview_waits_for_what_it_draws_and_a_page_for_its_panes;
mod a_root_arranges_a_childs_bars_once_it_holds_them;
mod a_root_changes_the_tree_of_the_dock_the_user_changed;
mod a_root_dock_hosts_the_dock_its_child_declares_in_place_of_the_childs_tab;
mod a_root_draws_a_joined_editors_bar_and_moves_it_as_the_editor_asks;
mod a_root_focuses_the_joined_empty_pane_the_host_focuses;
mod a_root_gives_a_joined_editors_dock_bar_to_the_tab_hosting_it;
mod a_root_gives_a_tab_two_levels_down_its_owners_menu_block_and_dialog;
mod a_root_hosts_a_childs_dock_again_after_the_child_withdraws_and_redeclares_it;
mod a_root_lets_go_of_a_docked_child_whose_tab_names_another_editor;
mod a_root_shows_the_joined_tab_whose_body_the_host_focuses;
mod a_tab_shown_again_on_a_display_of_its_own_scale_is_laid_out_at_it;
mod a_window_opened_in_a_docked_tab_body_opens_over_that_tab;
mod an_alert_in_a_view_that_opens_windows_covers_the_whole_view;
mod an_editor_not_docked_draws_its_dock_itself_and_declares_nothing;
mod an_editors_content_is_the_node_it_named_not_the_whole_view;
mod an_open_beui_overlay_is_reported_over_the_child_it_covers;
mod each_frame_of_a_session_moves_its_clock_on_by_one_step;
mod fingers_that_tap_a_docked_editors_tab_undo_in_the_editor;
mod the_frame_and_the_preview_of_one_block_both_load_its_content;
mod what_a_control_of_the_host_opens_hangs_from_it_and_closes_as_it_is_pressed_again;
mod what_a_frame_changes_of_a_dock_goes_with_it_and_asks_for_no_other;

fn session<A: BeuiRoot>(block_type: Uuid) -> EditorSession {
    let mut session = EditorSession::new(
        EditorInstanceId(0),
        Host::default(),
        Box::new(BeuiApp::<A>::open),
        Box::new(BeuiApp::<A>::views),
    );
    let block = OpeningKind::Block(OpenBlock {
        block_id: Uuid::new_v4(),
        block_type,
        view_block: None,
        page_origin: String::new(),
        host_palette: false,
    });
    session.open(block, EditorContext::default());
    session
}

fn frame(session: &mut EditorSession, top_bar: TopBar) {
    session.place(
        &[ScreenPlacement {
            screen: ScreenId(0),
            instance: EditorInstanceId(0),
            view: ViewId::MAIN,
            surface: 1,
            width: 800,
            height: 600,
            scale_factor: 1.0,
            raster: 1.0,
        }],
        &[ScreenRequest {
            screen: ScreenId(0),
            instance: EditorInstanceId(0),
            view: ViewId::MAIN,
            placement: ViewPlacement::Parent(ParentView::Main),
            metrics: ViewportMetrics {
                logical: be_sdk_api::Vec2 { x: 800.0, y: 600.0 },
                visible: be_sdk_api::Pos2::ZERO,
                pixel_width: 800,
                pixel_height: 600,
                scale_factor: 1.0,
                raster: 1.0,
            },
            frame: Some(FrameSpec {
                top_bar,
                anchor: None,
            }),
            windows: false,
            host_place: None,
            origin: None,
            docked: false,
            anchor_space: None,
            fit: false,
            shown: be_sdk_api::EditorShown::default(),
            insets: Default::default(),
            effects: Default::default(),
        }],
    );
}

fn dock_screen(shown: View, screen: u64, docked: bool) -> (ScreenPlacement, ScreenRequest) {
    let width = 400 + 100 * screen as u32;
    let placement = ScreenPlacement {
        screen: ScreenId(screen),
        instance: EditorInstanceId(0),
        view: shown.id,
        surface: screen as u32 + 1,
        width,
        height: 300,
        scale_factor: 1.0,
        raster: 1.0,
    };
    let request = ScreenRequest {
        screen: ScreenId(screen),
        instance: EditorInstanceId(0),
        view: shown.id,
        placement: shown.placement,
        metrics: ViewportMetrics {
            logical: be_sdk_api::Vec2 {
                x: width as f32,
                y: 600.0,
            },
            visible: be_sdk_api::Pos2::ZERO,
            pixel_width: width,
            pixel_height: 600,
            scale_factor: 1.0,
            raster: 1.0,
        },
        frame: shown.is_main().then(FrameSpec::default),
        windows: false,
        host_place: None,
        origin: None,
        docked: docked && shown.is_main(),
        anchor_space: None,
        fit: false,
        shown: be_sdk_api::EditorShown::default(),
        insets: Default::default(),
        effects: Default::default(),
    };
    (placement, request)
}

fn show_docked(session: &mut EditorSession, screens: &[(View, u64)], docked: bool) {
    let (placements, requests): (Vec<_>, Vec<_>) = screens
        .iter()
        .map(|(shown, screen)| dock_screen(*shown, *screen, docked))
        .unzip();
    session.place(&placements, &requests);
    let framed: Vec<_> = screens.iter().map(|(shown, _)| shown.id).collect();
    session.frame(&framed);
    session.frame(&framed);
}

fn dock_messages(session: &mut EditorSession) -> Vec<be_sdk_api::DockMessage> {
    let mut commit = be_sdk_api::LayoutCommit {
        serial: 0,
        sizes: Vec::new(),
        reports: Vec::new(),
        windows: Vec::new(),
        children: Vec::new(),
        window_requests: Vec::new(),
        docks: Vec::new(),
        editors: Vec::new(),
        views: Vec::new(),
    };
    session.report_states(&mut commit);
    commit.docks
}

fn hosted_tabs(tabs: &[u64], visible: &[u64], focused: Option<u64>) -> be_sdk_api::DockUpdate {
    use be_sdk_api::DockTabPath;
    let own = |tabs: &[u64]| tabs.iter().copied().map(DockTabPath::own).collect();
    be_sdk_api::DockUpdate::Hosted(Some(be_sdk_api::DockHosted {
        arranged: be_sdk_api::DockArranged::default(),
        tabs: own(tabs),
        focused: focused.map(DockTabPath::own),
        shown: None,
        visible: own(visible),
        fullscreen: None,
        mode: be_sdk_api::DockMode::Tiled,
        covers: Vec::new(),
        areas: Vec::new(),
        windows: Vec::new(),
        pointed: None,
        called: None,
        carried: None,
    }))
}

/// An update that has the dock show tab 1, its stage, and `bar` at `placement`.
fn hosted_stage(
    bar: u64,
    owner: Option<u64>,
    placement: be_sdk_api::DockBarPlacement,
) -> be_sdk_api::DockUpdate {
    let mut hosted = hosted_tabs(&[1], &[1], Some(1));
    if let be_sdk_api::DockUpdate::Hosted(Some(hosted)) = &mut hosted {
        hosted.arranged.bars.push(be_sdk_api::DockPlacedBar {
            bar: be_sdk_api::DockTabPath::own(bar),
            owner: owner.map(be_sdk_api::DockTabPath::own),
            placement,
            hidden: false,
            home: None,
            display: None,
        });
    }
    hosted
}

fn dock_tab(tab: u64, title: &str) -> be_sdk_api::DockTab {
    be_sdk_api::DockTab {
        tab: be_sdk_api::DockTabPath::own(tab),
        node: own_node(&tab.to_string()),
        within: None,
        key: tab.to_string(),
        title: title.to_owned(),
        glyph: String::new(),
        closable: false,
        adds: false,
        may_rename: false,
        back_closes: true,
        unread: 0,
        side_pane_of: None,
        group: None,
        notice: None,
        picture: None,
        may_fullscreen: false,
        may_hide: false,
        view: Default::default(),
    }
}

fn dock_of(tabs: Vec<be_sdk_api::DockTab>) -> be_sdk_api::DockDeclaration {
    be_sdk_api::DockDeclaration {
        closed: Vec::new(),
        lifted: Vec::new(),
        focus: None,
        groups: Vec::new(),
        tabs,
        dialogs: Vec::new(),
        bars: Vec::new(),
    }
}

fn own_node(name: &str) -> be_sdk_api::DockNodeId {
    be_sdk_api::DockNodeId::Own(name.to_owned())
}

fn dock_node(
    id: &str,
    parent: Option<&str>,
    place: be_sdk_api::DockNodePlace,
    kind: be_sdk_api::DockNodeKind,
) -> be_sdk_api::DockTreeNode {
    be_sdk_api::DockTreeNode {
        id: own_node(id),
        parent: parent.map(|id| be_sdk_api::DockParent {
            up: 0,
            id: own_node(id),
        }),
        place,
        kind,
    }
}

fn dock_stack() -> be_sdk_api::DockStack {
    be_sdk_api::DockStack {
        active: None,
        vertical: false,
        icons_only: false,
        sidebar: 180.0,
        keep: false,
        area: None,
        empty: None,
        bare: false,
        hide_empty_bar: false,
        first_page_of: None,
    }
}

/// A layout tree of one pane, `stack`, that holds `tabs`.
fn pane_tree(stack: be_sdk_api::DockStack, tabs: &[u64]) -> Vec<be_sdk_api::DockTreeNode> {
    use be_sdk_api::{DockNodeKind, DockNodePlace, DockTabHold};
    let pane = dock_node(
        "pane",
        None,
        DockNodePlace::Body,
        DockNodeKind::Stack(stack),
    );
    let tabs = tabs.iter().zip(0..).map(|(tab, at)| {
        let kind = DockNodeKind::Tab(DockTabHold::Locked);
        dock_node(&tab.to_string(), Some("pane"), DockNodePlace::At(at), kind)
    });
    std::iter::once(pane).chain(tabs).collect()
}

/// What the host says of the layout tree numbered `tree`, `nodes`, of a dock joined in `child`'s
/// in place of the tab `tab` of the one `owner` leads to but its last step, or `child`'s own.
fn joined_tree(
    child: be_sdk_api::ChildId,
    tree: u64,
    owner: &[be_sdk_api::ChildId],
    tab: u64,
    nodes: Vec<be_sdk_api::DockTreeNode>,
) -> [be_sdk_api::DockUpdate; 2] {
    let edit = be_sdk_api::OwnedTree::default().change(nodes, Vec::new());
    let edit = edit.expect("it is a tree").expect("it holds something");
    [
        be_sdk_api::DockUpdate::Joined(be_sdk_api::DockJoined {
            child,
            tree,
            owner: owner.to_vec(),
            tab,
            block: DOCKED_CHILD,
        }),
        be_sdk_api::DockUpdate::ChildEdit(be_sdk_api::DockJoinedEdit { child, tree, edit }),
    ]
}

/// What the host says of `child`'s dock as it declares it, laid out as `nodes`.
fn child_dock(
    child: be_sdk_api::ChildId,
    declaration: be_sdk_api::DockDeclaration,
    nodes: Vec<be_sdk_api::DockTreeNode>,
) -> Vec<be_sdk_api::DockUpdate> {
    let declared = be_sdk_api::DockUpdate::Child(be_sdk_api::DockDeclaredChild {
        child,
        declaration: Some(declaration),
    });
    std::iter::once(declared)
        .chain(joined_tree(child, 1, &[], 0, nodes))
        .collect()
}

thread_local! {
    static BODIES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    static EDITED_WITH: std::cell::Cell<Option<beui::reactive::Signal<Option<Uuid>>>> =
        const { std::cell::Cell::new(None) };
    static CLOSED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    // Each dock tab's block and menu, recorded by the test editor for these tests to read.
    #[allow(clippy::type_complexity)]
    static DOCK_TABS: std::cell::RefCell<Vec<(Option<Uuid>, beui::reactive::Memo<Vec<beui::styled::MenuNode>>)>> =
        const { std::cell::RefCell::new(Vec::new()) };
    static LAYOUT: std::cell::Cell<Option<beui::dock::DockingLayout<u64>>> =
        const { std::cell::Cell::new(None) };
    static WAITS: std::cell::Cell<Option<Waits>> = const { std::cell::Cell::new(None) };
    static BAR: std::cell::Cell<Option<beui::dock::DockBarControl>> =
        const { std::cell::Cell::new(None) };
    /// What `BarredRoot`'s editor says the keyboard takes.
    static KEYBOARD: std::cell::Cell<Option<beui::reactive::ReadSignal<f32>>> =
        const { std::cell::Cell::new(None) };
    static BAR_EMPTY: std::cell::Cell<Option<beui::reactive::Signal<bool>>> =
        const { std::cell::Cell::new(None) };
    static BAR_ASKING: std::cell::Cell<Option<beui::reactive::Signal<bool>>> =
        const { std::cell::Cell::new(None) };
}

const DOCKED_CHILD: Uuid = Uuid::from_u128(11);
const DOCKED_CHILD_TYPE: Uuid = Uuid::from_u128(12);

#[beui::reactive::component]
fn CountedBody(editor: crate::Editor) -> beui::NodeId {
    use crate::ChildBlock;
    use beui::reactive::*;
    BODIES.with(|built| built.set(built.get() + 1));
    let edited_with = create_signal(None);
    EDITED_WITH.with(|held| held.set(Some(edited_with)));
    view! {
        <beui::styled::List spacing=beui::styled::Space::None>
            <ChildBlock
                editor={editor}
                block={move || {
                    let target = crate::ChildTarget::new(DOCKED_CHILD, DOCKED_CHILD_TYPE);
                    Some(target.edited_with(edited_with.get()))
                }}
                mode=be_sdk_api::ChildMode::Live
                on_state={move |_: crate::ChildState| {}}
                docked_tab={RenderFn::new(|docked: crate::ChildDockTab| {
                    DOCK_TABS.with(|tabs| tabs.borrow_mut().push((docked.owner, docked.menu)));
                    beui::dock::dock_menu(docked.menu);
                    docked.body
                })}
            />
        </beui::styled::List>
    }
}

struct DockedRoot;

#[beui::reactive::component]
impl crate::BeuiRoot for DockedRoot {
    #[beui::reactive::component]
    fn View(editor: crate::Editor) -> beui::styled::Root {
        use beui::dock::{DockPane, DockTab, Docking, DockingLayout};
        use beui::reactive::*;
        let layout = DockingLayout::<u64>::new();
        LAYOUT.with(|held| held.set(Some(layout)));
        view! {
            <beui::styled::Root>
                <Docking layout>
                    <DockPane id="tabs">
                        <DockTab id=1u64 title="One">
                            <CountedBody editor />
                        </DockTab>
                        <DockTab
                            id=2u64
                            title="Two"
                            on_close={move || CLOSED.with(|closed| closed.set(true))}
                        >
                            <beui::styled::Frame />
                        </DockTab>
                    </DockPane>
                </Docking>
            </beui::styled::Root>
        }
    }
}

/// What `LoadingRoot` waits for: two panes on its first page, and a picture.
#[derive(Clone, Copy)]
struct Waits {
    panes: [beui::reactive::Signal<bool>; 2],
    picture: beui::reactive::Signal<bool>,
    picture_fails: beui::reactive::Signal<bool>,
    picture_empty: beui::reactive::Signal<bool>,
}

struct LoadingRoot;

#[beui::reactive::component]
impl crate::BeuiRoot for LoadingRoot {
    #[beui::reactive::component]
    fn View(editor: crate::Editor) -> beui::styled::Root {
        use crate::LoadingPane;
        use beui::dock::{DockPane, DockTab, Docking, DockingLayout};
        use beui::reactive::*;
        let _ = editor;
        let layout = DockingLayout::<u64>::new();
        let waits = Waits {
            panes: [create_signal(true), create_signal(true)],
            picture: create_signal(true),
            picture_fails: create_signal(false),
            picture_empty: create_signal(false),
        };
        WAITS.set(Some(waits));
        let [first, second] = waits.panes;
        crate::hold_picture_until(move || match waits.picture.get() {
            true if waits.picture_fails.get() => Err(Pending::Failed(String::new())),
            true => Err(Pending::Loading),
            false => Ok(()),
        });
        view! {
            <beui::styled::Root>
                <Docking layout>
                    <DockPane id="tabs">
                        <DockTab id=1u64 title="One">
                            <beui::styled::List spacing=beui::styled::Space::None>
                                <Show value={first}>
                                    <LoadingPane label="First" />
                                </Show>
                                <Show value={second}>
                                    <LoadingPane label="Second" />
                                </Show>
                            </beui::styled::List>
                        </DockTab>
                        <DockTab id=2u64 title="Two">
                            <beui::styled::Frame />
                        </DockTab>
                    </DockPane>
                </Docking>
            </beui::styled::Root>
        }
    }

    #[beui::reactive::component]
    fn Preview(editor: crate::Editor) -> beui::NodeId {
        use beui::reactive::*;
        let _ = editor;
        let waits = WAITS.get().expect("the frame is built first");
        crate::hold_picture_until(move || match waits.picture.get() {
            true if waits.picture_fails.get() => Err(Pending::Failed(String::new())),
            true => Err(Pending::Loading),
            false => Ok(()),
        });
        crate::no_picture_while(move || waits.picture_empty.get());
        view! {
            <beui::styled::Frame />
        }
    }
}

fn docked_session() -> EditorSession {
    DOCK_TABS.with(|tabs| tabs.borrow_mut().clear());
    BODIES.with(|built| built.set(0));
    CLOSED.with(|closed| closed.set(false));
    session::<DockedRoot>(Uuid::new_v4())
}

#[beui::reactive::component]
fn BarProbe() -> beui::NodeId {
    use beui::reactive::*;
    let bar = beui::dock::use_dock_bar();
    BAR.with(|held| held.set(bar));
    let upright =
        create_memo(move || bar.is_some_and(|bar| bar.direction() == beui::Direction::Vertical));
    let length = |length: f32| beui::styled::Length::Size(beui::styled::Size::Custom(length));
    let empty = create_signal(false);
    BAR_EMPTY.with(|held| held.set(Some(empty)));
    let sized = move |vertical: f32, across: f32| match (empty.get(), upright.get()) {
        (true, _) => length(0.0),
        (false, true) => length(vertical),
        (false, false) => length(across),
    };
    let width = create_memo(move || sized(24.0, 120.0));
    let height = create_memo(move || sized(120.0, 24.0));
    let asking = create_signal(false);
    BAR_ASKING.with(|held| held.set(Some(asking)));
    view! {
        <beui::styled::Frame width={width} height={height}>
            <beui::styled::Layers>
                <Show value={move || !empty.get()}>
                    <beui::dock::styled::DockBarGrip />
                </Show>
                <beui::styled::Dialog
                    open={asking}
                    title="Power off?"
                    actions={Vec::new()}
                    on_dismiss={move || asking.set(false)}
                >
                    <beui::styled::Frame />
                </beui::styled::Dialog>
            </beui::styled::Layers>
        </beui::styled::Frame>
    }
}

struct BarredRoot;

#[beui::reactive::component]
impl crate::BeuiRoot for BarredRoot {
    #[beui::reactive::component]
    fn View(editor: crate::Editor) -> beui::styled::Root {
        use beui::dock::{DockBar, DockBarPlacement, DockEdge};
        use beui::dock::{DockPane, DockTab, Docking, DockingLayout};
        use beui::reactive::*;
        KEYBOARD.with(|held| held.set(Some(crate::EditorExt::keyboard_takes(&editor))));
        let layout = DockingLayout::<u64>::new();
        LAYOUT.with(|held| held.set(Some(layout)));
        view! {
            <beui::styled::Root>
                <Docking layout>
                    <DockPane id="stage" bare=true>
                        <DockTab id=1u64 title="Stage">
                            <beui::styled::Frame />
                        </DockTab>
                    </DockPane>
                    <DockBar
                        id=3u64
                        parent=1u64
                        placement=DockBarPlacement::Over(DockEdge::Top, beui::dock::DockAlign::Center)
                    >
                        <BarProbe />
                    </DockBar>
                </Docking>
            </beui::styled::Root>
        }
    }
}

fn barred_session() -> EditorSession {
    BAR.with(|held| held.set(None));
    session::<BarredRoot>(Uuid::new_v4())
}

struct DockBarredRoot;

#[beui::reactive::component]
impl crate::BeuiRoot for DockBarredRoot {
    #[beui::reactive::component]
    fn View(editor: crate::Editor) -> beui::styled::Root {
        use beui::dock::{DockBar, DockBarPlacement, DockEdge};
        use beui::dock::{DockPane, DockTab, Docking, DockingLayout};
        use beui::reactive::*;
        let _ = editor;
        let layout = DockingLayout::<u64>::new();
        LAYOUT.with(|held| held.set(Some(layout)));
        view! {
            <beui::styled::Root>
                <Docking layout>
                    <DockPane id="stage" bare=true>
                        <DockTab id=1u64 title="Stage">
                            <beui::styled::Frame />
                        </DockTab>
                    </DockPane>
                    <DockBar
                        id=3u64
                        placement=DockBarPlacement::Beside(DockEdge::Bottom, beui::dock::DockAlign::Center)
                    >
                        <BarProbe />
                    </DockBar>
                </Docking>
            </beui::styled::Root>
        }
    }
}

fn dock_barred_session() -> EditorSession {
    BAR.with(|held| held.set(None));
    session::<DockBarredRoot>(Uuid::new_v4())
}

struct TwoPaneRoot;

#[beui::reactive::component]
impl crate::BeuiRoot for TwoPaneRoot {
    #[beui::reactive::component]
    fn View(editor: crate::Editor) -> beui::styled::Root {
        use beui::dock::{DockPane, DockSplit, DockTab, Docking, DockingLayout, SplitSize};
        use beui::reactive::*;
        let layout = DockingLayout::<u64>::new();
        LAYOUT.with(|held| held.set(Some(layout)));
        view! {
            <beui::styled::Root>
                <Docking layout>
                    <DockSplit id="root" size={SplitSize::Fraction(0.5)}>
                        <DockPane id="joined">
                            <DockTab id=1u64 title="One">
                                <CountedBody editor />
                            </DockTab>
                        </DockPane>
                        <DockPane id="other">
                            <DockTab id=2u64 title="Two">
                                <beui::styled::Frame />
                            </DockTab>
                        </DockPane>
                    </DockSplit>
                </Docking>
            </beui::styled::Root>
        }
    }
}

/// Wide enough that the dock tiles both panes rather than stacking the focused one.
const WIDE: &[(View, u64)] = &[(View::MAIN, 4)];

/// A root whose tab 1 holds a child that joins `joined_dock` to the root's dock, with the focus
/// then given to tab 2 in the other pane.
fn joined_then_away() -> (EditorSession, beui::dock::DockingLayout<u64>) {
    DOCK_TABS.with(|tabs| tabs.borrow_mut().clear());
    let mut session = session::<TwoPaneRoot>(Uuid::new_v4());
    show_docked(&mut session, WIDE, false);
    let child = session.placed_children(ViewId::MAIN)[0].child;
    dock_messages(&mut session);
    session.host().receive_dock_updates(joined_dock(child));
    show_docked(&mut session, WIDE, false);
    show_docked(&mut session, WIDE, false);
    dock_messages(&mut session);
    let layout = LAYOUT
        .with(std::cell::Cell::get)
        .expect("the app made its layout");
    layout.show(&2);
    show_docked(&mut session, WIDE, false);
    assert_eq!(
        layout.focused(),
        Some(2),
        "the other pane's tab has the focus"
    );
    (session, layout)
}

/// The child the root placed for the joined dock's view of `tab`: a tab's body, or an empty pane's.
fn joined_body(session: &EditorSession, tab: u64) -> be_sdk_api::ChildId {
    session
        .placed_children(ViewId::MAIN)
        .iter()
        .find(|placed| {
            matches!(&placed.content, be_sdk_api::ChildContent::DockTab(path) if path.tab == tab)
        })
        .map(|placed| placed.child)
        .unwrap_or_else(|| panic!("the root places the joined dock's view of {tab}"))
}

/// A joined dock as a session's: a files pane holding tab 5 beside an editors pane with no tabs,
/// whose empty view is 9, both locked as the workspace's are.
fn joined_dock(child: be_sdk_api::ChildId) -> Vec<be_sdk_api::DockUpdate> {
    use be_sdk_api::{
        DockArea, DockDirection, DockLength, DockNodeKind, DockNodePlace, DockSide, DockStack,
        DockTabHold,
    };
    let pane = |key: &str, empty: Option<u64>, second: bool| {
        let stack = DockStack {
            keep: true,
            area: Some(DockArea {
                key: key.to_owned(),
                locked: true,
            }),
            empty,
            ..dock_stack()
        };
        let side = DockSide {
            second,
            length: DockLength::Share(0.5),
        };
        let place = DockNodePlace::Side(side);
        dock_node(key, Some("main"), place, DockNodeKind::Stack(stack))
    };
    let split = DockNodeKind::Split(DockDirection::Horizontal);
    let nodes = vec![
        dock_node("main", None, DockNodePlace::Body, split),
        pane("files", None, false),
        dock_node(
            "5",
            Some("files"),
            DockNodePlace::At(0),
            DockNodeKind::Tab(DockTabHold::Locked),
        ),
        pane("editors", Some(9), true),
    ];
    child_dock(child, dock_of(vec![dock_tab(5, "Files")]), nodes)
}
