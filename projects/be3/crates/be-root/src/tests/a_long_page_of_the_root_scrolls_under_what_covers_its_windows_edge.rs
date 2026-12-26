use be_wasm_root_api::{CoreFailure, HostView, SafeArea};
use beui_paint_format::Content;

use super::*;
use crate::ONBOARDING_SURFACE;

const COVERED: f32 = 48.0;

fn covered(time: u64) -> FrameRequest {
    let windows = vec![ShownWindow {
        window: None,
        size: window(),
        safe_area: SafeArea {
            bottom: COVERED,
            ..SafeArea::default()
        },
    }];
    FrameRequest {
        windows,
        ..request(time)
    }
}

/// How far down the page's text reaches, no further than the window.
fn lowest(root: &mut Root, time: &mut u64) -> f32 {
    for _ in 0..30 {
        *time += 1;
        root.frame(covered(*time), Instant::now() + PATIENT)
            .expect("the root draws");
    }
    own_paintings_of(root, covered(*time))
        .into_iter()
        .find(|(id, _)| *id == u64::from(ONBOARDING_SURFACE))
        .map(|(_, painting)| painting.frame.primitives)
        .expect("the root paints the page")
        .iter()
        .filter_map(|primitive| match &primitive.content {
            Content::Glyph(glyph) => Some(glyph.rect[3].min(primitive.clip[3])),
            _ => None,
        })
        .fold(0.0, f32::max)
}

/// A page the root shows for the stack or the host passes under the platform's bar as it
/// scrolls, and its end comes to rest clear of it.
#[test]
fn a_long_page_of_the_root_scrolls_under_what_covers_its_windows_edge() {
    use be_lib_ui_types::input::{Input, ScrollDelta};
    let mut root = embedding();
    let mut time = 1;
    let message = vec!["This device's copy of the blocks cannot be read."; 60];
    show_core(
        &mut root,
        HostView {
            failure: Some(CoreFailure {
                message: message.join("\n"),
            }),
            ..HostView::default()
        },
    );
    let (width, height) = WINDOW;
    assert!(
        lowest(&mut root, &mut time) > height - COVERED,
        "the page shows under the bar"
    );

    let events: Vec<be_lib_ui_types::input::Timed> = vec![
        Input::PointerMoved(be_lib_geometry::pos2(width / 2.0, height / 2.0)).into(),
        Input::Scroll(ScrollDelta::Pixels(be_lib_geometry::vec2(0.0, -9000.0))).into(),
    ];
    root.input(None, 1.0, be_lib_ui_types::input::encode(&events))
        .expect("the root takes input");
    let end = lowest(&mut root, &mut time);
    assert!(
        end > height / 2.0 && end <= height - COVERED,
        "its end rests clear of the bar, at {end}"
    );
}
