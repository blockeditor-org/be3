use super::*;

/// A view an ask gave the keyboard whose editor settled what it places with nothing filling it
/// is done handing it on: a child placed over it later (the person opening something there)
/// does not take the keyboard from it.
#[test]
fn a_view_settled_with_nothing_filling_it_hands_the_keyboard_on_to_nothing_after() {
    // App 5's editor 1 places child 1, whose app 9's editor 4 shows its main view, 100 points
    // square, in the layer 201, and has settled placing nothing there.
    let outer = up(1, ChildMode::Live);
    {
        let mut nested = outer.editor.nested.borrow_mut();
        *nested = placing(Vec::new());
        nested.instance = 9;
        nested.placers = vec![(LayerId(201), EditorInstanceId(4), ViewId::MAIN)];
        let mut view = screen();
        view.instance = EditorInstanceId(4);
        view.metrics.logical = be_lib_geometry::vec2(100.0, 100.0);
        nested.requests = vec![view];
        nested.placing = [(EditorInstanceId(4), ViewId::MAIN)].into_iter().collect();
    }
    let nested = Rc::clone(&outer.editor);
    let mut children = placing(vec![outer]);
    ask(&mut children, 1, 1);
    assert_eq!(
        keyboard(&mut children, Some(PLACER), &[]),
        Some(KeyboardMove::Into(LayerId(201)))
    );
    assert_eq!(keyboard(&mut children, Some(LayerId(201)), &[]), None);

    let mut filling = up(7, ChildMode::Live);
    filling.placer = EditorInstanceId(4);
    filling.placement.own_frame = true;
    nested.nested.borrow_mut().shown = vec![filling];
    assert_eq!(keyboard(&mut children, Some(LayerId(201)), &[]), None);
    assert_eq!(
        keyboard(&mut children, Some(LayerId(201)), &[]),
        None,
        "the keyboard stays in the view"
    );
}
