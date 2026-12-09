use super::*;
use be_sdk_api::{ChildPlacements, DockMessage, PresentedFrame};
mod a_child_comes_or_goes_only_with_the_frame_its_placer_draws_it_in;
mod a_frame_held_for_its_children_is_dropped_when_the_app_stops_or_restarts;
mod a_frame_whose_children_wait_for_the_poll_is_shown_with_them;
mod a_frames_dock_messages_wait_with_the_children_it_places;
mod presents_taken_in_late_are_heard_in_order_at_the_poll;

fn manifest() -> AppManifest {
    be_sdk_manifest::manifest_from_json(
        r#"{
            "id": "test.switcher",
            "name": "Switcher",
            "version": "0.1.0",
            "editors": {"main": {
                "id": "00000000-0000-4000-8000-00000000e41d",
                "edits": "00000000-0000-4000-8000-0000000000d4",
                "display_name": "Switcher",
                "icon": "x",
                "views": ["Main"]
            }},
            "entry_point": "test.switcher.wasm"
        }"#,
    )
    .expect("the manifest is valid")
}
fn placing(serial: u64, instances: &[u64]) -> Heard {
    Heard::LaidOut(Box::new(LayoutCommit {
        serial,
        sizes: Vec::new(),
        reports: Vec::new(),
        windows: Vec::new(),
        children: instances
            .iter()
            .map(|instance| ChildPlacements {
                instance: EditorInstanceId(*instance),
                view: ViewId::MAIN,
                children: Vec::new(),
                occluders: Vec::new(),
            })
            .collect(),
        window_requests: Vec::new(),
        docks: Vec::new(),
    }))
}
fn presented(serial: u64, sequence: u64) -> Heard {
    Heard::Presented(PresentCommit {
        serial,
        repaint_after_micros: None,
        animating: false,
        input_waiting: false,
        presented: Some(PresentedFrame {
            sequence,
            damage: Vec::new(),
            painted: Vec::new(),
            loading: Vec::new(),
        }),
    })
}
fn frame(presents: u64) -> Frame {
    Frame {
        textures: Vec::new(),
        presents,
        damage: None,
    }
}
fn unpainted(serial: u64) -> Heard {
    Heard::Presented(PresentCommit {
        serial,
        repaint_after_micros: None,
        animating: false,
        input_waiting: false,
        presented: None,
    })
}
