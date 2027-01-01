use beui_types::layer::{OverlayAnchor, Placement};
use beui_types::{ItemSize, Rect, Vec2, WindowId, WindowLevel, WindowPlacement, WindowSpec};

use super::*;

fn spec(id: WindowId) -> WindowSpec {
    WindowSpec {
        id,
        group: None,
        size: Vec2::splat(100.0),
        placement: WindowPlacement::AtPointer,
        title: None,
        icon: None,
        notice: None,
        role: Default::default(),
        level: WindowLevel::Normal,
        fit: None,
    }
}

#[test]
fn a_node_moved_from_one_overlay_to_another_is_in_the_others_window() {
    let _root = beui_reactive::RootScope::new();
    let mut document = Document::new();
    document.windows.opens.set(true);
    let list = document.create_list(beui_types::Direction::Vertical, 0.0);
    document.set_root(list.id());
    let [one, other] = [(); 2].map(|()| {
        let window = WindowId::next();
        let overlay = document.create_overlay(OverlayAnchor::Rect(Rect::EVERYTHING), Placement::At);
        document.set_overlay_window(overlay, Some(spec(window)));
        let holder = document.create_frame();
        document.set_overlay_content(overlay, Some(holder.id()));
        document.append_child(list, overlay.id(), ItemSize::Intrinsic);
        (window, holder)
    });
    let held = document.create_frame();
    let inside = document.create_frame();
    document.set_frame_child(held, Some(inside.id()));
    document.set_frame_child(one.1, Some(held.id()));
    assert_eq!(document.window_of(inside.id()), one.0);

    document.set_frame_child(one.1, None);
    document.set_frame_child(other.1, Some(held.id()));
    assert_eq!(document.window_of(inside.id()), other.0);

    document.set_frame_child(other.1, None);
    document.append_child(list, held.id(), ItemSize::Intrinsic);
    assert_eq!(document.window_of(inside.id()), WindowId::MAIN);
}
