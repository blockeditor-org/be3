use super::*;
use crate::{
    EditorInstanceId, ViewId,
    shell_types::{ClipItem, DragOver, DropAction, SurfaceEvent},
};

fn over(editor: u64, drag: Option<DragOver>) -> AppInput {
    AppInput::Surface {
        instance: EditorInstanceId(editor),
        event: SurfaceEvent::Drag(drag),
    }
}

fn at(x: f32) -> DragOver {
    DragOver {
        view: ViewId::MAIN,
        pos: Pos2::new(x, 0.0),
        items: None,
        action: DropAction::Move,
        dropped: false,
        own: false,
    }
}

/// A busy app is told where a drag hangs now and what it carries, however far it moved since. What
/// it is dropped on, or leaves, it is told of apart, as of a drag over another editor.
#[test]
fn a_drag_that_hangs_takes_the_place_of_where_it_hung_before() {
    let items = Some(vec![ClipItem {
        format: "be3/files".to_owned(),
        data: Vec::new(),
        refs: Vec::new(),
    }]);
    let comes = DragOver {
        items: items.clone(),
        ..at(0.0)
    };
    let dropped = DragOver {
        dropped: true,
        ..at(9.0)
    };
    let mut waiting = Vec::new();
    for (editor, drag) in [
        (1, Some(comes)),
        (1, Some(at(1.0))),
        (1, Some(at(2.0))),
        (1, None),
        (1, Some(at(3.0))),
        (2, Some(at(4.0))),
        (2, Some(at(5.0))),
        (2, Some(dropped.clone())),
        (2, Some(at(6.0))),
    ] {
        AppInput::queue(&mut waiting, over(editor, drag));
    }
    let carries = DragOver { items, ..at(2.0) };
    assert_eq!(
        waiting,
        [
            over(1, Some(carries)),
            over(1, None),
            over(1, Some(at(3.0))),
            over(2, Some(at(5.0))),
            over(2, Some(dropped)),
            over(2, Some(at(6.0))),
        ]
    );
}
