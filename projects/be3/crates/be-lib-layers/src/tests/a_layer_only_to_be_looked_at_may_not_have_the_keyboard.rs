use super::*;

#[test]
fn a_layer_only_to_be_looked_at_may_not_have_the_keyboard() {
    let mut leaving = layer(2, pos2(0.0, 0.0), (400, 400));
    leaving.input.inert = true;
    let mut layers = window(vec![layer(1, pos2(0.0, 0.0), (400, 400)), leaving]);
    let keyable = |layers: &WindowLayers| [1, 2, 3].map(|id| layers.keyable(LayerId(id)));
    assert_eq!(
        keyable(&layers),
        [true, false, false],
        "the third is not there"
    );
    layers.layers[1].input.inert = false;
    assert_eq!(keyable(&layers), [true, true, false]);
}
