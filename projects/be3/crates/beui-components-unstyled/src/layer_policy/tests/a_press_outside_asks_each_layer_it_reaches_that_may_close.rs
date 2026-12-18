use super::*;

#[test]
fn a_press_outside_asks_each_layer_it_reaches_that_may_close() {
    let popover = layer(0, LayerPolicy::Pass, true);
    let pinned = layer(0, LayerPolicy::Pass, false);
    let menu = layer(0, LayerPolicy::BlocksAll, true);
    assert_eq!(
        targets(
            &LayerEvent::PressOutside {
                layers: vec![3, 2, 1]
            },
            &[base(), popover, pinned, menu]
        ),
        [Target::Layer(3), Target::Layer(1)],
        "each layer the core says the press fell outside of closes, in the order given, \
         unless it may not"
    );
    assert_eq!(
        targets(&LayerEvent::Asked { layer: 0 }, &[base()]),
        [],
        "the base layer never closes"
    );
}
