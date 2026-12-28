use beui_types::ItemSize;

use super::*;
use crate::layer::Within;
use beui_types::Direction;

#[test]
fn what_window_a_node_is_in_is_looked_for_again_only_when_one_moved_or_went() {
    let _root = beui_reactive::RootScope::new();
    let mut document = Document::new();
    let list = document.create_list(Direction::Vertical, 0.0);
    document.set_root(list.id());
    let row = document.create_frame();
    let holder = document.create_frame();
    document.set_frame_child(holder, Some(row.id()));
    let offset = document.create_offset(holder.id());
    document.append_child(list, offset.id(), ItemSize::Intrinsic);
    assert_eq!(document.within(row.id()), Some(Within::Root));

    let found = document.arena.above();
    document.set_offset_value(offset, 20.0);
    let more = document.create_frame();
    document.append_child(list, more.id(), ItemSize::Intrinsic);
    assert_eq!(document.within(more.id()), Some(Within::Root));
    assert_eq!(
        document.arena.above(),
        found,
        "a scroll, and a row that came"
    );

    document.remove_node(holder.id());
    assert_eq!(document.within(row.id()), None, "what held it went");
}
