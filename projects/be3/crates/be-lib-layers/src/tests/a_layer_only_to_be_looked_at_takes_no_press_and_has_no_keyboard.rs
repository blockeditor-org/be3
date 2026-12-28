use super::*;

#[test]
fn a_layer_only_to_be_looked_at_takes_no_press_and_has_no_keyboard() {
    let mut leaving = layer(2, pos2(0.0, 0.0), (400, 400));
    leaving.input.inert = true;
    let mut layers = window(vec![layer(1, pos2(0.0, 0.0), (400, 400)), leaving]);
    let keyable = |layers: &WindowLayers| [1, 2, 3].map(|id| layers.keyable(LayerId(id)));
    assert_eq!(
        keyable(&layers),
        [true, false, false],
        "the third is not there"
    );
    layers.window.layers[1].input.captures = true;
    let at = pos2(10.0, 10.0);
    assert_eq!(layers.topmost(at), Some(LayerId(1)), "nor takes a press");
    assert!(layers.keyable(LayerId(1)), "nor keeps one, or the keyboard");
    layers.window.layers[1].input.inert = false;
    layers.window.layers[1].input.captures = false;
    assert_eq!(layers.topmost(at), Some(LayerId(2)));
    assert_eq!(keyable(&layers), [true, true, false]);
}
