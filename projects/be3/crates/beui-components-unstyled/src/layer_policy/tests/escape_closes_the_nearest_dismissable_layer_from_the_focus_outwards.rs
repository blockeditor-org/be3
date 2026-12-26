use super::*;

#[test]
fn escape_closes_the_nearest_dismissable_layer_from_the_focus_outwards() {
    let menu = layer(0, LayerPolicy::BlocksAll, true);
    let pinned = layer(1, LayerPolicy::BlocksAll, false);
    let submenu = layer(1, LayerPolicy::BlocksAll, true);
    let layers = [base(), menu, pinned, submenu];

    assert_eq!(
        targets(&LayerEvent::Escape { from: 3 }, &layers),
        [Target::Layer(3)]
    );
    assert_eq!(
        targets(&LayerEvent::Escape { from: 2 }, &layers),
        [Target::Layer(1)],
        "a layer that may not close passes Escape to the one it was opened from"
    );
    assert_eq!(
        targets(&LayerEvent::Escape { from: 0 }, &layers),
        [],
        "with the focus in the base layer, Escape closes nothing"
    );
}
