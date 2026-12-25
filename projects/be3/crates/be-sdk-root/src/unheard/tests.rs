use be_lib_geometry::pos2;
use be_sdk_api::{ClipItem, DropAction, ViewId};
use uuid::Uuid;

use super::*;

mod a_drag_that_leaves_before_its_blocks_are_named_is_never_heard;
mod a_drag_that_moves_before_its_blocks_are_named_is_heard_where_it_is_by_then;

/// A drag at `x`, said to be of `items`, each naming its blocks.
fn drag(x: f32, items: Option<&[&[Uuid]]>) -> DragOver {
    let item = |refs: &&[Uuid]| {
        ClipItem::of_body(
            "be3/any-format".to_owned(),
            be_sdk_api::clipboard::ClipBody {
                data: Vec::new(),
                refs: refs.to_vec(),
            },
        )
    };
    DragOver {
        view: ViewId(0),
        pos: pos2(x, 0.0),
        items: items.map(|items| items.iter().map(item).collect()),
        action: DropAction::Move,
        dropped: false,
        own: false,
    }
}
