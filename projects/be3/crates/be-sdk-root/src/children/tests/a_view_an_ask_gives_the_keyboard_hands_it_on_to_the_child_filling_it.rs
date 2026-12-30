use super::*;

/// A view an ask gave the keyboard hands it on to the one child placed live with a frame of its
/// own that fills it, as be-host does (a workspace's Files tab, whose view is Files alone): once
/// that child is placed, while the view still holds the keyboard.
#[test]
fn a_view_an_ask_gives_the_keyboard_hands_it_on_to_the_child_filling_it() {
    // App 5's editor 1 places child 1, whose app 9's editor 4 shows its main view, 100 points
    // square, in the layer 201.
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
    }
    let nested = Rc::clone(&outer.editor);
    let mut children = placing(vec![outer]);
    ask(&mut children, 1, 1);
    assert_eq!(
        keyboard(&mut children, Some(PLACER), &[]),
        Some(KeyboardMove::Into(LayerId(201)))
    );
    assert_eq!(
        keyboard(&mut children, Some(LayerId(201)), &[]),
        None,
        "nothing fills the view yet"
    );

    // A child over all of it without a frame of its own (a card on a canvas) takes nothing.
    let mut card = up(6, ChildMode::Live);
    card.placer = EditorInstanceId(4);
    nested.nested.borrow_mut().shown = vec![card];
    assert_eq!(keyboard(&mut children, Some(LayerId(201)), &[]), None);
    assert_eq!(keyboard(&mut children, Some(LayerId(201)), &[]), None);

    // Editor 4 places child 7 over all of its view, live with a frame of its own.
    let mut filling = up(7, ChildMode::Live);
    filling.placer = EditorInstanceId(4);
    filling.placement.own_frame = true;
    nested.nested.borrow_mut().shown = vec![filling];
    assert_eq!(
        keyboard(&mut children, Some(LayerId(201)), &[]),
        Some(KeyboardMove::Into(LayerId(207))),
        "the view hands the keyboard on to the child filling it"
    );
    assert_eq!(
        keyboard(&mut children, Some(LayerId(207)), &[]),
        None,
        "and that is all"
    );

    // With that child there as the view is asked for, it is the one that takes the keyboard.
    ask(&mut children, 1, 2);
    assert_eq!(
        keyboard(&mut children, Some(PLACER), &[]),
        Some(KeyboardMove::Into(LayerId(207)))
    );
    assert_eq!(keyboard(&mut children, Some(LayerId(207)), &[]), None);
}
