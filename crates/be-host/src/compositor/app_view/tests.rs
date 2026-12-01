use super::*;
use be_host_runtime::HostContent;
use be_sdk_api::{ChildLayer, ChildMode, HostWindowId, TopBar};
use be_sdk_api::{EditorInstanceId, ViewId};
use beui::PointerButton;

mod a_child_moving_into_another_view_of_its_instance_keeps_its_node_and_follows_it;
mod a_child_moving_out_of_a_view_during_layout_leaves_no_removed_node_to_paint;
mod a_mouse_pan_drag_leaves_the_editor_holding_no_press;
mod a_pan_drag_asked_for_late_pans_from_the_press;
mod a_rebuilt_catcher_takes_the_keyboard_its_view_had_unless_it_went_elsewhere;
mod a_view_grown_past_its_last_placement_shows_its_backdrop_there;
mod an_ask_at_its_commit_ends_blurs_or_waits;
mod an_ask_lands_on_the_view_showing_its_childs_content_and_ends_once_withdrawn;
mod the_view_opened_last_of_those_that_want_the_keyboard_holds_it;

pub(super) fn child(clip: Rect) -> HostChild {
    HostChild {
        child: ChildId(7),
        frame_owner: false,
        own_frame: false,
        takes_frame: false,
        top_bar: TopBar::Hidden,
        content: HostContent::Window(HostWindowId(1)),
        rect: clip,
        view_rect: clip,
        occluders: Vec::new(),
        clip,
        layer: ChildLayer::Above,
        mode: ChildMode::Active,
        intrinsic: None,
        fit: None,
        rotation: 0.0,
        opacity: 1.0,
        corner_radius: 0.0,
        dialog: None,
        anchored: None,
        keyboard: false,
        sheet: false,
        anchor: None,
        fullscreen: false,
    }
}

pub(super) fn placed(children: Vec<HostChild>) -> PlacedView {
    PlacedView {
        error: None,
        rect: Rect::ZERO,
        clip: Rect::ZERO,
        loading: false,
        base: Vec::new(),
        floating: Vec::new(),
        marks: Vec::new(),
        floating_rects: Vec::new(),
        overlay_rects: Vec::new(),
        scrims: Vec::new(),
        drawing: Vec::new(),
        claims: Vec::new(),
        held: None,
        drawn: None,
        children,
        anchored: Vec::new(),
        blocks_owner: false,
        holes: Vec::new(),
        cursor: None,
        ime: None,
        handles_back: false,
        wants_keyboard: false,
        keyboard_toggles: None,
        intercepted_keys: Vec::new(),
        pastes: Vec::new(),
        clipboard_keys: false,
        every_sample: false,
        work_area: None,
        used: None,
        backdrop: None,
        reported: false,
    }
}
