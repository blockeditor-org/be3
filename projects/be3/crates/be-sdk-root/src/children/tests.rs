use be_lib_geometry::{Rect, pos2};
use be_sdk_api::{ChildContent, ChildId, ChildLayer, ChildMode, ChildPlacement, TopBar};

use super::*;
use crate::Kept;
use crate::embedded::tests::{asked_frames, draws, holds_docked, needs_frame, running};
use crate::visits::{Visits, visits};
use uuid::Uuid;

mod a_bars_glass_lies_over_all_that_the_page_under_it_places;
mod a_block_placed_in_several_places_gets_an_editor_in_each;
mod a_child_a_dock_keeps_unplaced_costs_a_frame_nothing;
mod a_child_in_a_dock_tabs_body_is_docked_before_its_editor_is_first_asked_for_screens;
mod a_child_in_a_world_its_placer_pans_and_all_within_it_is_on_a_canvas;
mod a_child_is_asked_for_its_place_at_its_placers_raster;
mod a_child_kept_placed_keeps_its_editor_and_one_placed_no_longer_goes;
mod a_child_placed_in_a_dock_tabs_body_joins_its_placers_dock;
mod a_child_placed_to_fit_its_content_is_asked_for_at_most_that_room;
mod a_child_placed_with_an_intrinsic_size_is_laid_out_at_it_and_drawn_at_its_zoom;
mod a_child_taken_back_takes_the_input_once_it_is_entered_anew;
mod a_child_takes_the_presses_only_where_it_shows;
mod a_child_taking_its_placers_frame_is_asked_for_that_frame_with_its_place_as_content;
mod a_child_taking_the_frame_is_hit_but_where_its_placers_world_shows;
mod a_child_taking_the_frame_or_giving_it_back_goes_with_its_picture;
mod a_child_that_opens_fails_or_is_refused_takes_no_frame;
mod a_child_that_shows_what_is_behind_it_lies_on_its_placers_backdrop;
mod a_childs_dock_views_keep_their_screens_while_placed;
mod a_childs_layer_keeps_its_own_hit_while_it_places_children_of_its_own;
mod a_dialog_child_runs_in_an_editor_of_its_own;
mod a_dialog_in_a_view_anchored_to_an_edge_opens_as_a_sheet;
mod a_dock_lies_on_its_glass_among_its_bodies;
mod a_dock_run_again_with_its_bodies_where_they_were_settles_nothing;
mod a_docked_child_whose_place_another_editor_takes_closes;
mod a_docked_childs_main_view_has_the_size_of_what_its_dock_shows_of_it;
mod a_folder_of_blocks_whose_content_does_not_come_keeps_few_editors_until_the_stack_connects;
mod a_frame_asks_for_the_next_picture_once_the_late_one_before_came;
mod a_frame_drawn_again_asks_its_apps_in_the_rounds_it_has_left;
mod a_frame_goes_without_the_picture_only_of_an_app_that_shows_something;
mod a_frame_waits_for_an_editor_its_settling_opens_though_it_told_no_app;
mod a_host_panel_that_shows_is_settled_no_more_than_once;
mod a_joined_docks_body_is_its_owners_dock_view_framed_where_it_holds_the_content;
mod a_kept_picture_says_how_large_its_block_wants_to_be;
mod a_keyboard_ask_ends_while_a_layer_of_its_editors_traps_the_keyboard;
mod a_keyboard_ask_for_a_child_not_up_takes_the_keyboard_out_and_gives_it_once_up;
mod a_keyboard_ask_for_a_host_panel_moves_the_keyboard_into_the_surface_drawing_it;
mod a_keyboard_ask_for_a_host_panel_waits_in_its_placers_layer_until_it_is_drawn;
mod a_keyboard_ask_for_a_host_panel_withdrawn_before_it_is_drawn_ends;
mod a_keyboard_ask_for_a_program_window_moves_the_keyboard_into_it;
mod a_keyboard_ask_never_takes_the_keyboard_from_outside_its_editor;
mod a_keyboard_ask_whose_layer_goes_moves_the_keyboard_into_the_layer_the_child_shows_in_now;
mod a_new_keyboard_ask_moves_the_keyboard_into_a_child_that_shows;
mod a_new_keyboard_ask_while_the_last_stands_again_is_kept;
mod a_new_picture_in_a_dock_tab_has_the_root_look_at_no_other;
mod a_new_picture_of_one_app_has_the_root_look_at_no_other;
mod a_page_top_is_told_once_and_again_where_it_changes;
mod a_picture_goes_with_the_persons_access_and_is_drawn_anew_as_what_it_shows_changes;
mod a_picture_of_a_late_app_that_shows_in_its_own_frame_has_the_next_wait_too;
mod a_picture_of_a_view_that_lacks_something_for_good_shows_and_is_not_kept;
mod a_picture_that_lacks_what_it_should_show_is_not_its_blocks;
mod a_place_shown_as_a_preview_and_back_keeps_its_last_picture;
mod a_placed_childs_view_is_its_place_at_its_scale_over_its_content;
mod a_placer_is_hit_everywhere_but_where_its_children_that_take_input_are;
mod a_placers_occluders_take_the_presses_over_its_children;
mod a_press_elsewhere_ends_the_root_docks_ask_for_the_keyboard;
mod a_press_on_a_menu_of_a_child_taking_the_frame_leaves_it_that;
mod a_press_outside_a_child_taking_the_frame_takes_the_frame_back;
mod a_press_outside_an_active_child_takes_it_back_and_escape_does_not;
mod a_preview_is_drawn_anew_once_its_places_size_has_rested;
mod a_preview_is_drawn_anew_only_where_its_picture_does_not_serve;
mod a_preview_is_laid_out_at_its_intrinsic_size_whatever_the_zoom;
mod a_preview_of_a_block_with_nothing_to_picture_is_shown_as_its_label;
mod a_preview_shows_its_editors_preview_view_and_is_never_its_main_views_editor;
mod a_program_window_is_a_host_layer_at_its_place_as_big_as_its_place;
mod a_render_kept_has_one_that_came_late_asked_for_again;
mod a_render_still_running_at_its_timeout_asks_for_a_frame_and_a_settle_then;
mod a_render_whose_app_takes_long_to_start_is_not_given_up;
mod a_slow_opening_holds_the_frame_it_began_in_and_none_after;
mod a_thumbnail_is_asked_for_at_most_its_pixels_along_a_side;
mod a_thumbnail_whose_view_still_loads_past_the_timeout_gives_up_its_turn_and_waits_on;
mod a_view_an_ask_gives_the_keyboard_hands_it_on_to_the_child_filling_it;
mod a_view_hands_the_keyboard_on_once_its_editors_popover_is_gone;
mod a_view_holding_the_editors_content_is_the_one_whose_frame_a_child_takes;
mod a_view_of_a_dock_that_closed_is_let_go_of_and_one_only_hidden_is_not;
mod a_view_settled_with_nothing_filling_it_hands_the_keyboard_on_to_nothing_after;
mod an_active_child_that_gave_its_frame_back_reads_inactive_to_its_placer;
mod an_app_whose_editor_has_yet_to_close_is_kept_under_memory_pressure;
mod an_opening_not_answered_by_the_deadline_holds_up_no_frame;
mod at_most_renders_at_once_thumbnails_are_drawn_at_a_time;
mod children_stack_in_the_order_they_were_placed_whatever_they_show;
mod each_placer_above_a_child_hears_the_keyboard_went_into_it;
mod every_editor_hears_that_the_shell_lays_out_as_on_a_phone;
mod glass_is_offered_under_bars_and_what_hangs_over_a_page_and_no_other_view;
mod nobody_sees_what_a_hidden_editor_places;
mod only_an_active_or_live_child_with_no_frame_of_its_own_takes_a_framed_view;
mod only_the_largest_previews_keep_their_editors_open;
mod taking_the_frame_back_takes_it_from_every_child_of_that_view;
mod the_last_picture_of_an_app_shown_late_shows_once_it_came;
mod trying_a_thing_again_places_it_anew_wherever_it_is_placed;
mod what_a_child_placed_out_of_sight_anchors_is_out_of_sight_too;
mod what_a_render_shows_inside_it_is_drawn_in_turns_of_its_own;
mod what_a_view_and_its_popover_lie_on_is_listed_right_under_each;
mod what_a_window_asks_as_it_opens_waits_until_it_is_placed;
mod what_an_app_stopped_on_runs_alone_until_it_stopped_too_often;
mod what_was_given_up_on_is_forgotten_in_time_once_no_place_shows_it;

/// A block child placed at `rect` in its placer's view, `mode`, under it.
fn placed(rect: Rect, mode: ChildMode) -> ChildPlacement {
    ChildPlacement {
        child: ChildId(7),
        content: ChildContent::Block {
            block_id: Uuid::from_bytes([1; 16]),
            block_type: Uuid::from_bytes([2; 16]),
            view_block: None,
            editor: None,
        },
        rect,
        clip: rect,
        own_frame: false,
        top_bar: TopBar::Hidden,
        corner_radii: [0.0; 4],
        layer: ChildLayer::Below,
        mode,
        intrinsic: None,
        fit: None,
        opacity: 1.0,
        follows_view: false,
        dialog: None,
        docks: None,
        anchor: None,
        fullscreen: false,
        stands: 0,
        keyboard_ask: 0,
        insets: Default::default(),
    }
}

/// The child `placement` places in editor 1's main view, as `settle` takes it in.
fn wanted(placement: ChildPlacement) -> Child {
    Child::placed(
        EditorInstanceId(1),
        ViewId::MAIN,
        1.0,
        placement,
        false,
        None,
    )
    .expect("a block child placed to run its editor is shown")
}

/// The layer showing editor 1's main view, in app 5.
const PLACER: LayerId = LayerId(100);

/// Children of app 5, whose editor 1's main view `PLACER` shows, placing `shown`.
fn placing(shown: Vec<Child>) -> Children {
    Children {
        instance: 5,
        placers: vec![(PLACER, EditorInstanceId(1), ViewId::MAIN)],
        shown,
        ..Children::default()
    }
}

/// A child `id` of editor 1 showing block `[id; 16]`, placed `mode`, whose app is up and shows
/// in the layer `200 + id`.
fn up(id: u64, mode: ChildMode) -> Child {
    let mut placement = placed(rect((0.0, 0.0), (100.0, 100.0)), mode);
    placement.child = ChildId(id);
    if let ChildContent::Block { block_id, .. } = &mut placement.content {
        *block_id = Uuid::from_bytes([id as u8; 16]);
    }
    let mut child = wanted(placement);
    child.layer = Some(LayerId(200 + id));
    child.up = true;
    child
}

/// Has `child` show `app`'s editor `editor`.
fn shows(child: &Child, app: &Embedded, editor: EditorInstanceId) {
    *child.editor.showing.borrow_mut() = Showing::Shown {
        hosted: Hosted {
            app: app.clone(),
            editor,
            name: "Child".to_owned(),
            preview: true,
            pan_and_zoom: false,
            pan: be_wasm_stack_api::PanMode::TwoFinger,
            shows: Uuid::nil(),
            hosts_windows: false,
        },
        embedded: true,
    };
}

/// Editor 1's placements as a settle hears them, asking with `serial` that `child` take the
/// keyboard.
fn ask(children: &mut Children, child: u64, serial: u64) {
    let mut asking = HashMap::default();
    asking.insert(EditorInstanceId(1), (serial, ChildId(child)));
    children.hear_asks(asking);
}

/// Where the children's asks move the keyboard, with it in `focused` and every layer drawn but
/// `hidden`.
fn keyboard(
    children: &mut Children,
    focused: Option<LayerId>,
    hidden: &[LayerId],
) -> Option<KeyboardMove> {
    children.keyboard(&|_| false, focused, &|layer| !hidden.contains(&layer))
}

/// Editor 1's main view, 400 by 300 points at 2 pixels a point.
pub(crate) fn screen() -> ScreenRequest {
    ScreenRequest {
        screen: ScreenId(1),
        instance: EditorInstanceId(1),
        view: ViewId::MAIN,
        placement: be_sdk_api::ViewPlacement::Parent(be_sdk_api::ParentView::Main),
        frame: None,
        metrics: be_sdk_api::ViewportMetrics {
            logical: be_lib_geometry::vec2(400.0, 300.0),
            visible: pos2(0.0, 0.0),
            pixel_width: 800,
            pixel_height: 600,
            scale_factor: 2.0,
            raster: 2.0,
        },
        windows: false,
        host_place: None,
        origin: None,
        docked: false,
        anchor_space: None,
        fit: false,
        shown: be_sdk_api::EditorShown::default(),
        insets: Default::default(),
        effects: Default::default(),
    }
}

/// Placed active, as the `serial`th that was entered.
fn entered(serial: u64) -> ChildMode {
    ChildMode::Active(serial.try_into().expect("a serial grows from 1"))
}

fn rect(min: (f32, f32), max: (f32, f32)) -> Rect {
    Rect::from_min_max(pos2(min.0, min.1), pos2(max.0, max.1))
}

/// A host panel editor 1 placed as child 9, which the root draws in its own surface, shown in
/// the layer 300 once `shown`.
fn panel(shown: bool) -> (PanelPlace, ChildPlacement, Option<Layer>) {
    let mut placement = placed(rect((0.0, 0.0), (100.0, 100.0)), ChildMode::Live);
    placement.child = ChildId(9);
    placement.content = ChildContent::Host(be_sdk_api::HostPanel::Performance);
    let place = PanelPlace {
        editor: EditorInstanceId(1),
        view: ViewId::MAIN,
        child: ChildId(9),
        panel: be_sdk_api::HostPanel::Performance,
        size: be_lib_geometry::vec2(100.0, 100.0),
        raster: 1.0,
        sheet: None,
    };
    let layer = be_lib_layers::Layer {
        id: LayerId(300),
        surface: be_lib_layers::Surface::Root(1),
        size: (100, 100),
        transform: be_lib_layers::Affine::IDENTITY,
        clip: rect((0.0, 0.0), (100.0, 100.0)),
        corner_radii: [0.0; 4],
        opacity: 1.0,
        fill: None,
        effect: None,
        shown: true,
        keeps_finger: false,
        input: be_lib_layers::LayerInput::default(),
    };
    (place, placement, shown.then_some(layer))
}

/// How `looked_at`'s apps show.
#[derive(Clone, Copy, PartialEq)]
enum Place {
    Card,
    /// In the open tabs of the placer's dock.
    Tab,
    /// In tabs of its that are hidden: the dock keeps them and places none.
    HiddenTab,
    /// In the open tabs of its dock, where it then names another editor for each block.
    TakenTab,
}

/// What the root looks at in a frame that one of the `count` apps it shows draws anew, as a scroll
/// in it does, laid out as it was.
fn looked_at(count: u64, place: Place) -> Visits {
    let docked = place != Place::Card;
    let executor = be_wasm_ops::guest::Executor::new(Box::new(|_, _| {
        be_wasm_ops::guest::Serve::Done(be_wasm_ops::Outcome::Err(be_wasm_ops::OpError::Canceled))
    }));
    executor.enter(|| {
        let parent = running("placer", &[1]);
        let placements = || {
            let children = (0..count).map(|at| {
                let left = 10.0 * at as f32;
                let mut child = placed(rect((left, 0.0), (left + 10.0, 100.0)), ChildMode::Live);
                child.child = ChildId(at);
                child.own_frame = true;
                child.docks = docked.then_some(3);
                if let ChildContent::Block { block_id, .. } = &mut child.content {
                    *block_id = Uuid::from_bytes([at as u8 + 1; 16]);
                }
                child
            });
            vec![ChildPlacements {
                instance: EditorInstanceId(1),
                view: ViewId::MAIN,
                after: None,
                children: children.collect(),
                occluders: Vec::new(),
            }]
        };
        let apps: Vec<Embedded> = (0..count).map(|at| running("child", &[100 + at])).collect();
        let shown = placements()
            .remove(0)
            .children
            .into_iter()
            .zip(&apps)
            .zip(100..);
        let shown = shown.map(|((placement, app), editor)| {
            let child = wanted(placement);
            shows(&child, app, EditorInstanceId(editor));
            child
        });
        let mut children = placing(shown.collect());
        let mut embedding = Embedding::new(LayerId(5));
        for app in apps.iter().chain([&parent]) {
            embedding.embed(app.clone());
        }
        let surface = SurfaceSpec {
            format: be_sdk_api::SurfaceFormat::Rgba8Unorm,
            render: true,
        };
        let fonts = Rc::new(Fonts {
            replace: false,
            faces: Vec::new(),
        });
        let spawning = Spawning::new(surface, fonts, || {});
        let mut kept = Kept::default();
        let mut frame = |children: &mut Children, now: u64| {
            let main = screen();
            parent.show_editor(EditorInstanceId(1), vec![main.clone()]);
            let now = Duration::from_millis(now);
            children.settle(
                &parent,
                EditorInstanceId(1),
                &[Uuid::from_bytes([9; 16])],
                &mut embedding,
                &spawning,
                now,
            );
            let layers = kept.get(|| {
                let mut layers = Vec::new();
                if let Some(layer) = parent.layer(main.screen, Pos2::ZERO) {
                    children.layers(
                        &main,
                        (layer, Vec::new()),
                        None,
                        &mut layers,
                        &mut Escaping::default(),
                    );
                }
                layers
            });
            let layers = layers.clone();
            let shown = layers.len();
            let window = be_lib_layers::WindowLayers {
                window: None,
                layers,
            };
            embedding.drew(be_lib_layers::LayerList {
                windows: vec![window],
            });
            embedding.describe(None, be_lib_geometry::vec2(400.0, 300.0));
            shown
        };
        parent.show_editor(EditorInstanceId(1), vec![screen()]);
        draws(&parent, placements());
        frame(&mut children, 1);
        for app in &apps {
            draws(app, Vec::new());
        }
        frame(&mut children, 2);
        assert_eq!(frame(&mut children, 3) as u64, count + 1, "every app shows");
        if docked {
            holds_docked(&parent, (0..count).map(ChildId));
            frame(&mut children, 4);
            // Each shows a view of its own dock too.
            for child in &children.shown {
                let (_, editor) = child.hosted().expect("it is shown");
                child.editor.tab_screen(editor, 4);
            }
        }
        if place == Place::HiddenTab {
            let mut none = placements();
            none[0].children.clear();
            draws(&parent, none);
            frame(&mut children, 5);
            let kept = children.shown.iter().filter(|child| !child.placed);
            assert_eq!(kept.count() as u64, count, "the dock keeps them");
        }
        if place == Place::TakenTab {
            let before: Vec<_> = children.shown.iter().filter_map(Child::hosted).collect();
            let mut others = placements();
            for child in &mut others[0].children {
                if let ChildContent::Block { editor, .. } = &mut child.content {
                    *editor = Some(Uuid::from_bytes([3; 16]));
                }
            }
            draws(&parent, others);
            frame(&mut children, 5);
            assert_eq!(
                children.shown.len() as u64,
                count,
                "one editor in each place"
            );
            for (_, editor) in before {
                assert!(
                    children
                        .shown
                        .iter()
                        .all(|child| { child.hosted().is_none_or(|(_, shown)| shown != editor) })
                );
            }
        }
        frame(&mut children, 6);
        let before = visits();
        draws(&apps[0], Vec::new());
        frame(&mut children, 7);
        let after = visits();
        Visits {
            settled: after.settled - before.settled,
            layered: after.layered - before.layered,
            described: after.described - before.described,
        }
    })
}

/// A preview of block `[id; 16]` whose thumbnail waits to be drawn, queued in turn.
fn queued(id: u64) -> Child {
    let mut placement = placed(rect((0.0, 0.0), (100.0, 100.0)), ChildMode::Preview);
    placement.child = ChildId(id);
    if let ChildContent::Block { block_id, .. } = &mut placement.content {
        *block_id = Uuid::from_bytes([id as u8; 16]);
    }
    let child = wanted(placement);
    let app = be_wasm_stack_api::EditorApp {
        app: "be3.canvas".to_owned(),
        module: "canvas.wasm".to_owned(),
        editor: Uuid::from_bytes([4; 16]),
        name: "Canvas".to_owned(),
        preview: true,
        pan_and_zoom: false,
        pan: be_wasm_stack_api::PanMode::TwoFinger,
        hosts_windows: false,
        extensions: Vec::new(),
    };
    let thumb = thumbnails::queue(
        &Rc::downgrade(&child.editor),
        None,
        app,
        vec![id as u8],
        false,
    );
    *child.editor.thumbnail.borrow_mut() = thumb;
    child
}

/// What a picture of `child` shows.
fn shown_by(child: &Child) -> thumbnails::Contents {
    thumbnails::contents(child, thumbnails::Shows::of(Vec::new()))
}

/// A picture drawn `size` pixels big in the theme there is, of a block that shows no other.
fn picture(size: (f32, f32)) -> thumbnails::Picture {
    thumbnails::Picture {
        image: 9,
        size: be_lib_geometry::vec2(size.0, size.1),
        light: crate::settings::light(),
        of: Rc::default(),
    }
}
