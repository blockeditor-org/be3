use super::*;

#[test]
fn a_back_handler_hears_its_layers_dismissal_first() {
    let mut sheet = layer(0, LayerPolicy::BlocksAll, true);
    sheet.back_handler = Some(3);
    sheet.dismiss_handler = Some(3);
    let layers = [base(), sheet];
    for event in [
        LayerEvent::Back,
        LayerEvent::Escape { from: 1 },
        LayerEvent::Asked { layer: 1 },
        LayerEvent::PressOutside { layers: vec![1] },
    ] {
        assert_eq!(targets(&event, &layers), [Target::Handler(3)], "{event:?}");
    }
}
