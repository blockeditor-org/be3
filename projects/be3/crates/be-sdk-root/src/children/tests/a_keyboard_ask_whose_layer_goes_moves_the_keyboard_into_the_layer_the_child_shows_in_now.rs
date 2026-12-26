use super::*;

#[test]
fn a_keyboard_ask_whose_layer_goes_moves_the_keyboard_into_the_layer_the_child_shows_in_now() {
    let mut children = placing(vec![up(1, ChildMode::Live)]);
    ask(&mut children, 1, 1);
    assert_eq!(
        keyboard(&mut children, Some(PLACER), &[]),
        Some(KeyboardMove::Into(LayerId(201)))
    );
    assert_eq!(keyboard(&mut children, Some(LayerId(201)), &[]), None);

    // The child lays out anew in another layer (a text whose dock joined its placer's shows its
    // content in its tab's body): the layer it was given the keyboard in goes, and the keyboard
    // with it, nowhere. The ask stands again, for the layer that shows the child now.
    children.shown[0].layer = Some(LayerId(301));
    assert_eq!(
        keyboard(&mut children, None, &[LayerId(201)]),
        Some(KeyboardMove::Into(LayerId(301)))
    );
    assert_eq!(keyboard(&mut children, Some(LayerId(301)), &[]), None);

    // Standing again while the child shows in no layer yet, the ask ends once the keyboard is
    // anywhere (a press in the placer): the child showing after takes nothing.
    children.shown[0].layer = None;
    assert_eq!(keyboard(&mut children, None, &[LayerId(301)]), None);
    assert_eq!(keyboard(&mut children, Some(PLACER), &[]), None);
    children.shown[0].layer = Some(LayerId(501));
    assert_eq!(keyboard(&mut children, None, &[]), None);

    // Once the keyboard went elsewhere (a press in the placer), the layer going takes nothing
    // back: the ask is over.
    children.shown[0].layer = Some(LayerId(301));
    ask(&mut children, 1, 2);
    assert_eq!(
        keyboard(&mut children, Some(PLACER), &[]),
        Some(KeyboardMove::Into(LayerId(301)))
    );
    assert_eq!(keyboard(&mut children, Some(PLACER), &[]), None);
    children.shown[0].layer = Some(LayerId(401));
    assert_eq!(keyboard(&mut children, None, &[LayerId(301)]), None);
}
