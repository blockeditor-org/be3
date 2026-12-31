use super::*;
use be_sdk_api::{
    DockArranged, DockChildEvent, DockChildHosted, DockDeclare, DockInstanceEdit,
    DockInstanceRequest, DockNodeId, DockNodeKind, DockNodePlace, DockParent, DockStack, DockTab,
    DockTabEvent, DockTabHold, DockTreeNode,
};

const ROOT: EditorInstanceId = EditorInstanceId(1);
const OUTER: EditorInstanceId = EditorInstanceId(2);
const INNER: EditorInstanceId = EditorInstanceId(3);
const OUTER_CHILD: ChildId = ChildId(10);
const INNER_CHILD: ChildId = ChildId(20);
const OUTER_BLOCK: Uuid = Uuid::from_u128(0xa);
const INNER_BLOCK: Uuid = Uuid::from_u128(0xb);

fn own(name: &str) -> DockNodeId {
    DockNodeId::Own(name.to_owned())
}

fn node(id: &str, parent: Option<&str>, place: DockNodePlace, kind: DockNodeKind) -> DockTreeNode {
    DockTreeNode {
        id: own(id),
        parent: parent.map(|id| DockParent { up: 0, id: own(id) }),
        place,
        kind,
    }
}

fn pane() -> DockTreeNode {
    let stack = DockStack {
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
    };
    node(
        "pane",
        None,
        DockNodePlace::Body,
        DockNodeKind::Stack(stack),
    )
}

/// A pane that holds `tabs`.
fn tree(tabs: &[(u64, &str)]) -> Vec<DockTreeNode> {
    let mut nodes = vec![pane()];
    for (at, (id, key)) in tabs.iter().enumerate() {
        let tab = DockNodeKind::Tab(DockTabHold::Locked);
        nodes.push(node(key, Some("pane"), DockNodePlace::At(at as u32), tab));
        let view = DockNodeKind::View(*id);
        let name = format!("{key}'s view");
        nodes.push(node(&name, Some(key), DockNodePlace::Body, view));
    }
    nodes
}

fn declaration(tabs: &[(u64, &str)]) -> DockDeclaration {
    DockDeclaration {
        closed: Vec::new(),
        lifted: Vec::new(),
        focus: None,
        groups: Vec::new(),
        tabs: tabs
            .iter()
            .map(|(id, key)| DockTab {
                tab: DockTabPath::own(*id),
                node: own(key),
                within: None,
                key: (*key).into(),
                title: (*key).into(),
                glyph: String::new(),
                closable: true,
                adds: false,
                back_closes: true,
                path: Vec::new(),
                unread: 0,
                side_pane_of: None,
                group: None,
                notice: None,
                picture: None,
                may_fullscreen: false,
                may_hide: false,
                view: Default::default(),
            })
            .collect(),
        dialogs: Vec::new(),
        bars: Vec::new(),
    }
}

const OUTER_TABS: [(u64, &str); 2] = [(1, "one"), (2, "nested")];
const INNER_TABS: [(u64, &str); 1] = [(5, "five")];

fn outer() -> DockDeclaration {
    declaration(&OUTER_TABS)
}

fn inner() -> DockDeclaration {
    declaration(&INNER_TABS)
}

fn declare(instance: EditorInstanceId, declaration: Option<DockDeclaration>) -> DockMessage {
    DockMessage::Declare(DockDeclare {
        instance,
        declaration,
    })
}

/// `instance` has the layout tree `held` as `change` makes it.
fn edits(
    held: &mut OwnedTree,
    instance: EditorInstanceId,
    put: Vec<DockTreeNode>,
    gone: Vec<DockNodeId>,
) -> DockMessage {
    let edit = held.change(put, gone).expect("it is a tree");
    let edit = edit.expect("it changes the tree");
    DockMessage::Edit(DockInstanceEdit { instance, edit })
}

fn path(via: &[ChildId], tab: u64) -> DockTabPath {
    DockTabPath {
        via: via.to_vec(),
        tab,
    }
}

fn of(instance: EditorInstanceId, child: ChildId) -> DockChild {
    DockChild { instance, child }
}

fn nested() -> Docks {
    let mut docks = Docks::default();
    docks.register(ROOT, "shell", None);
    docks.register(OUTER, "outer", Some(of(ROOT, OUTER_CHILD)));
    docks.register(INNER, "inner", Some(of(OUTER, INNER_CHILD)));
    docks.placed(
        ROOT,
        &[DockedChild {
            child: OUTER_CHILD,
            tab: 100,
            block: OUTER_BLOCK,
        }],
        None,
    );
    let laid_out = |instance, tabs| {
        let mut owned = OwnedTree::default();
        edits(&mut owned, instance, tree(tabs), Vec::new())
    };
    docks.heard("outer", vec![laid_out(OUTER, &OUTER_TABS)]);
    docks.heard("inner", vec![laid_out(INNER, &INNER_TABS)]);
    docks.heard("outer", vec![declare(OUTER, Some(outer()))]);
    docks.placed(
        OUTER,
        &[DockedChild {
            child: INNER_CHILD,
            tab: 2,
            block: INNER_BLOCK,
        }],
        None,
    );
    docks.heard("inner", vec![declare(INNER, Some(inner()))]);
    docks
}

fn spliced() -> DockDeclaration {
    let mut spliced = outer();
    let prefix = dock_prefix("nested", INNER_BLOCK);
    assert!(spliced.splice(2, INNER_CHILD, &prefix, &inner(), None));
    spliced
}

/// What `app` is told but of layout trees (`trees`).
fn updates(docks: &mut Docks, app: &str) -> Vec<(EditorInstanceId, DockUpdate)> {
    let mut queued: Vec<(EditorInstanceId, DockUpdate)> = Vec::new();
    for (to, update) in docks.take(app) {
        if matches!(
            update,
            DockUpdate::Joined(_)
                | DockUpdate::ChildEdit(_)
                | DockUpdate::Left(_)
                | DockUpdate::Edit(_)
        ) {
            continue;
        }
        // Of its dock or a child's, what it was told last.
        queued.retain(|(at, held)| {
            *at != to
                || match (held, &update) {
                    (DockUpdate::Hosted(_), DockUpdate::Hosted(_)) => false,
                    (DockUpdate::Child(held), DockUpdate::Child(now)) => held.child != now.child,
                    _ => true,
                }
        });
        queued.push((to, update));
    }
    queued
}

fn hosted(docks: &mut Docks, app: &str, instance: EditorInstanceId) -> DockHosted {
    match updates(docks, app).as_slice() {
        [(to, DockUpdate::Hosted(Some(hosted)))] if *to == instance => hosted.clone(),
        other => panic!("expected one hosted update, got {other:?}"),
    }
}

fn hosted_by_root() -> DockHosted {
    let spliced = spliced();
    DockHosted {
        arranged: DockArranged::default(),
        tabs: spliced.tabs.iter().map(|tab| tab.tab.clone()).collect(),
        focused: Some(path(&[INNER_CHILD], 5)),
        shown: None,
        visible: vec![path(&[], 1), path(&[INNER_CHILD], 5)],
        fullscreen: None,
        mode: be_sdk_api::DockMode::Tiled,
        covers: Vec::new(),
        areas: Vec::new(),
        windows: Vec::new(),
        pointed: None,
        called: None,
        carried: None,
    }
}

/// The root holds its child's tab as `hold`, having heard of the dock it has now.
fn host(docks: &mut Docks, hold: DockHold) {
    let mut sent = docks.sent.iter();
    let of = sent.find(|(_, sent)| sent.instance == OUTER && sent.root == ROOT);
    let tree = of.map_or(0, |(tree, _)| *tree);
    host_heard(docks, hold, tree);
}

/// The root holds its child's tab as `hold`, having heard of the dock whose tree is `tree`.
fn host_heard(docks: &mut Docks, hold: DockHold, tree: u64) {
    docks.heard(
        "shell",
        vec![DockMessage::Host(DockChildHosted {
            child: DockChild {
                instance: ROOT,
                child: OUTER_CHILD,
            },
            hold,
            tree,
        })],
    );
}

mod a_block_in_two_tabs_has_a_dock_in_each;
mod a_body_in_a_tab_the_root_shows_is_about_to_show_until_its_placer_says_so;
mod a_child_in_a_hidden_tab_stays_open_until_its_placer_lets_the_tab_go;
mod a_child_of_the_outermost_that_withdraws_its_dock_stays_until_it_is_placed;
mod a_closed_instance_withdraws_its_dock_from_the_root;
mod a_descendants_bar_is_placed_by_the_root_and_its_moves_reach_it;
mod a_docked_child_let_go_while_its_tab_shows_closes_and_in_a_hidden_tab_stays;
mod a_docked_child_stays_open_while_its_placer_hosts_or_declares_its_tab;
mod a_docked_child_that_declares_nothing_stays_a_plain_child;
mod a_docked_child_the_root_stops_hosting_stays_docked_until_the_root_places_it;
mod a_docks_own_bars_reach_the_root_and_come_back_to_each_level_as_its_own;
mod a_frame_childs_bars_lie_over_the_page_and_its_placers_bands_stay;
mod a_frame_childs_bars_take_the_place_of_its_placers_and_give_it_back;
mod a_layout_tree_reaches_each_root_that_shows_it_and_comes_back_changed;
mod a_nested_dock_reaches_the_root_spliced_into_its_placers;
mod a_placing_sent_before_the_root_heard_a_declaration_leaves_it_awaited_while_placed;
mod a_placing_sent_before_the_root_heard_a_declaration_leaves_it_awaited_while_unplaced;
mod a_request_reaches_the_root_through_each_placer;
mod a_spliced_childs_ask_for_details_reaches_its_placer;
mod a_tab_the_root_closes_is_closed_at_its_owner;
mod a_tab_two_levels_down_is_its_owners_view;
mod a_tabs_picture_is_sent_once_and_named_after;
mod an_app_the_host_and_the_root_changing_a_tree_at_random_come_to_the_same_one;
mod an_edit_that_is_no_tree_is_refused_and_told_once;
mod an_editor_shows_while_only_a_dock_joined_in_its_own_does;
mod messages_about_another_apps_instances_are_ignored;
mod moving_a_window_tells_the_apps_docked_in_it_nothing;
mod the_outermost_instances_dock_is_hosted_by_whoever_holds_the_docks;
mod the_root_places_a_descendants_dialog_and_empty_pane_bodies;
mod the_root_places_only_visible_tabs_of_its_docked_descendants;
mod what_the_root_hosts_is_split_into_each_instances_own_tabs;
