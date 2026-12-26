use super::*;

#[test]
fn back_goes_to_the_topmost_layer_that_takes_input_and_stops_at_one_that_blocks_all() {
    let tooltip = layer(0, LayerPolicy::Inert, true);
    let popover = layer(0, LayerPolicy::Pass, true);
    let pinned_dialog = layer(0, LayerPolicy::BlocksAll, false);
    let menu = layer(0, LayerPolicy::BlocksAll, true);

    assert_eq!(
        targets(&LayerEvent::Back, &[base(), popover, tooltip]),
        [Target::Layer(1)],
        "an inert layer is passed over"
    );
    assert_eq!(
        targets(&LayerEvent::Back, &[base(), menu, pinned_dialog]),
        [],
        "a layer that blocks all and may not close keeps back from the menu beneath it"
    );
    assert_eq!(
        targets(&LayerEvent::Back, &[base(), menu, popover]),
        [Target::Layer(2)]
    );
    let mut page = base();
    page.back_handler = Some(7);
    assert_eq!(
        targets(
            &LayerEvent::Back,
            &[page, layer(0, LayerPolicy::Pass, false)]
        ),
        [Target::Handler(7)],
        "past layers that let it through, the base layer's back handler hears it"
    );
    assert_eq!(targets(&LayerEvent::Back, &[base()]), []);
}
