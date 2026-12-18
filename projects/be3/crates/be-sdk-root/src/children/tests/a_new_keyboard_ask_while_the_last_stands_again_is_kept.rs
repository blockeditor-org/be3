use super::*;

#[test]
fn a_new_keyboard_ask_while_the_last_stands_again_is_kept() {
    let mut children = placing(vec![up(1, ChildMode::Live)]);
    ask(&mut children, 1, 1);
    assert_eq!(
        keyboard(&mut children, Some(PLACER), &[]),
        Some(KeyboardMove::Into(LayerId(201)))
    );
    assert_eq!(keyboard(&mut children, Some(LayerId(201)), &[]), None);

    // The layer it was given goes while the child shows in no layer: the ask stands again.
    children.shown[0].layer = None;
    assert_eq!(keyboard(&mut children, None, &[LayerId(201)]), None);

    // The editor asks anew for the same child in the same settle as a press in the placer: the
    // keyboard being somewhere ends the ask that stood again, not the new one, which takes the
    // keyboard out of the placer until the child shows, then into it.
    ask(&mut children, 1, 2);
    let out = keyboard(&mut children, Some(PLACER), &[]);
    children.shown[0].layer = Some(LayerId(501));
    let into = keyboard(&mut children, None, &[]);
    assert_eq!(
        (out, into),
        (
            Some(KeyboardMove::Out),
            Some(KeyboardMove::Into(LayerId(501)))
        )
    );
}
