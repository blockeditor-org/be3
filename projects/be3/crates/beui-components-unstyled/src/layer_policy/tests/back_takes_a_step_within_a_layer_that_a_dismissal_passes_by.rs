use super::*;

#[test]
fn back_takes_a_step_within_a_layer_that_a_dismissal_passes_by() {
    let mut sheet = layer(0, LayerPolicy::BlocksAll, true);
    sheet.back_handler = Some(3);
    let mut sliding = sheet;
    sliding.dismiss_handler = Some(2);
    for (sheet, dismissed) in [(sheet, Target::Layer(1)), (sliding, Target::Handler(2))] {
        let layers = [base(), sheet];
        assert_eq!(targets(&LayerEvent::Back, &layers), [Target::Handler(3)]);
        for event in [
            LayerEvent::Escape { from: 1 },
            LayerEvent::Asked { layer: 1 },
            LayerEvent::PressOutside { layers: vec![1] },
        ] {
            assert_eq!(targets(&event, &layers), [dismissed], "{event:?}");
        }
    }
}
