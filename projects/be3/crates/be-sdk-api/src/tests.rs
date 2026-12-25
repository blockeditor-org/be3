use super::*;
use be_lib_stable_hash::HashSet;

/// `value` reads back as it was from its bytes in the protocol's format (be-wasm-schema).
fn round_trips<T>(value: &T)
where
    T: be_wasm_schema::Encode
        + for<'any> be_wasm_schema::Decode<'any>
        + PartialEq
        + std::fmt::Debug,
{
    let bytes = be_wasm_schema::encode(value).expect("a protocol value encodes");
    assert_eq!(be_wasm_schema::decode::<T>(&bytes).as_ref(), Ok(value));
}

fn hello() -> Hello {
    Hello {
        app: AppIdentity {
            id: "demo".into(),
            name: "App Demo".into(),
            version: "1.0".into(),
        },
        surface: SurfaceSupport::Texture,
    }
}

fn frame(serial: u64) -> LayoutCommit {
    LayoutCommit {
        serial,
        sizes: Vec::new(),
        reports: Vec::new(),
        windows: Vec::new(),
        children: Vec::new(),
        window_requests: Vec::new(),
        docks: Vec::new(),
        editors: Vec::new(),
        views: Vec::new(),
    }
}

fn committed(children: ChildPlacements) -> LayoutCommit {
    LayoutCommit {
        children: vec![children],
        ..frame(1)
    }
}

fn anchored_report(screen: ScreenId, placement: AnchoredPlacement) -> FrameReport {
    let size = placement.rect.size();
    FrameReport {
        screen,
        content: None,
        painted: vec![Rect::from_min_size(Pos2::ZERO, size)],
        floating: vec![Rect::from_min_size(Pos2::ZERO, size)],
        floating_painted: Vec::new(),
        marks: Vec::new(),
        marks_painted: Vec::new(),
        scrims: Vec::new(),
        drawing: Vec::new(),
        claims: Vec::new(),
        keeps_focus: Vec::new(),
        description: None,
        anchored: Some(placement),
        laid_view: None,
        backdrop: None,
    }
}

fn anchored(parent: u64, anchor: ViewAnchor, rect: Rect) -> AnchoredPlacement {
    AnchoredPlacement {
        parent: ViewId(parent),
        anchor,
        rect,
        dismiss_on_outside_press: true,
        trigger: None,
        keyboard: true,
        blocks_owner: false,
    }
}

fn screen(
    screen: u64,
    instance: u64,
    pixel_width: u32,
    pixel_height: u32,
    scale_factor: f32,
) -> ScreenRequest {
    view_screen(
        View::MAIN,
        screen,
        instance,
        pixel_width,
        pixel_height,
        scale_factor,
    )
}

fn view_screen(
    view: View,
    screen: u64,
    instance: u64,
    pixel_width: u32,
    pixel_height: u32,
    scale_factor: f32,
) -> ScreenRequest {
    ScreenRequest {
        screen: ScreenId(screen),
        instance: EditorInstanceId(instance),
        view: view.id,
        placement: view.placement,
        frame: None,
        metrics: ViewportMetrics {
            logical: Vec2 {
                x: pixel_width as f32 / scale_factor,
                y: pixel_height as f32 / scale_factor,
            },
            visible: Pos2::ZERO,
            pixel_width,
            pixel_height,
            scale_factor,
            raster: scale_factor,
        },
        windows: false,
        host_place: None,
        origin: None,
        docked: false,
        anchor_space: None,
        fit: false,
        shown: crate::EditorShown::default(),
    }
}

mod a_childs_bar_and_bare_pane_splice_in_and_split_back_out_with_where_its_tabs_went;
mod a_childs_dock_splices_in_place_of_its_tab_and_splits_back_out;
mod a_description_keeps_every_kind_of_node_property;
mod a_dock_declaration_round_trips_and_nests;
mod a_frame_childs_bars_splice_in_place_of_its_parents_and_split_back_out;
mod a_frame_says_which_host_state_it_was_laid_out_against;
mod a_host_transform_maps_region_points_to_host_coordinates;
mod a_hosted_state_waiting_for_the_editor_is_replaced_by_the_latest;
mod a_hosting_tabs_bar_is_lent_to_the_dock_that_joins_in_its_place;
mod a_joined_docks_own_bar_is_lent_to_its_first_tab_and_comes_back_as_its_own;
mod a_layout_gives_each_shown_screen_its_own_surface;
mod a_paste_over_the_text_limit_arrives_in_pieces;
mod a_screen_readers_action_round_trips;
mod a_show_request_already_waiting_moves_to_the_end;
mod a_spliced_childs_group_names_the_tab_it_took;
mod a_tray_menu_nested_too_deeply_is_refused_while_nesting;
mod a_tree_sent_lets_go_of_what_is_cut_off_without_looking_at_the_rest;
mod a_view_says_its_actions_and_the_menu_that_names_some;
mod a_watch_answers_its_next_with_the_latest_change;
mod an_apps_event_streams_are_standing;
mod an_artifact_settings_child_round_trips;
mod an_intercepted_key_round_trips;
mod anchored_views_and_their_children_round_trip;
mod artifact_messages_round_trip;
mod block_types_round_trip;
mod child_placements_round_trip;
mod child_statuses_round_trip;
mod creation_children_round_trip;
mod creation_messages_round_trip;
mod dock_bar_requests_round_trip_and_reach_the_root_through_their_owner;
mod every_block_id_a_message_carries_is_visited;
mod every_key_round_trips;
mod frame_round_trips;
mod frame_screens_and_reports_round_trip;
mod host_panel_messages_round_trip;
mod host_window_messages_round_trip;
mod ime_messages_round_trip;
mod insets_give_the_content_area_of_a_view_resized_since_they_were_reported;
mod media_messages_round_trip;
mod notification_messages_round_trip;
mod open_messages_round_trip;
mod pointer_motion_round_trips;
mod power_messages_round_trip;
mod preference_messages_round_trip;
mod rejects_unordered_occluders;
mod rename_and_host_menu_children_round_trip;
mod touch_input_round_trips;
mod tray_messages_round_trip;
mod view_sizes_round_trip;
mod wifi_messages_round_trip;
mod window_requests_round_trip;
mod zoom_gesture_round_trips;

fn watched_round_trips<W: Watched>(value: W::Value)
where
    W::Value: std::fmt::Debug,
{
    round_trips(&value);
}

fn pane(depth: u32, key: &str, locked: bool) -> DockItem {
    DockItem {
        depth,
        kind: DockItemKind::Pane(DockPane {
            key: key.into(),
            active: Some(0),
            vertical: false,
            icons_only: false,
            sidebar: 180.0,
            keep: false,
            area: locked.then(|| key.into()),
            empty: None,
            bare: false,
            hide_empty_bar: false,
        }),
    }
}

fn tab(depth: u32, path: DockTabPath) -> DockItem {
    DockItem {
        depth,
        kind: DockItemKind::Tab(path),
    }
}

fn declared(path: DockTabPath, key: &str) -> DockTab {
    DockTab {
        tab: path,
        key: key.into(),
        title: key.into(),
        glyph: String::new(),
        closable: true,
        back_closes: true,
        unread: 0,
        group: None,
        notice: None,
        picture: None,
        may_fullscreen: false,
        may_hide: false,
        view: ViewState::default(),
    }
}

fn declaration() -> DockDeclaration {
    DockDeclaration {
        tree: DockTree {
            items: vec![
                DockItem {
                    depth: 0,
                    kind: DockItemKind::Split(DockSplit {
                        key: "main".into(),
                        direction: DockDirection::Horizontal,
                        size: DockSplitSize::First(260.0),
                    }),
                },
                pane(1, "files", true),
                tab(2, DockTabPath::own(1)),
                pane(1, "editors", false),
                tab(2, DockTabPath::own(2)),
                tab(2, DockTabPath::own(3)),
            ],
            focus: Some(DockTabPath::own(2)),
        },
        root: None,
        tabs: vec![
            declared(DockTabPath::own(1), "files"),
            declared(DockTabPath::own(2), "editor"),
            declared(DockTabPath::own(3), "nested"),
        ],
        dialogs: Vec::new(),
        bars: Vec::new(),
    }
}

fn child_declaration() -> DockDeclaration {
    DockDeclaration {
        tree: DockTree {
            items: vec![pane(0, "side", true), tab(1, DockTabPath::own(4))],
            focus: None,
        },
        root: None,
        tabs: vec![declared(DockTabPath::own(4), "side-tab")],
        dialogs: Vec::new(),
        bars: Vec::new(),
    }
}
