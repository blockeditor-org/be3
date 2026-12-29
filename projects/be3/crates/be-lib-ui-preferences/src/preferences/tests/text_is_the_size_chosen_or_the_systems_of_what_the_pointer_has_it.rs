use crate::{MainPointer, PreferenceLayer, Preferences, TextScale};

fn body(layer: PreferenceLayer) -> u32 {
    layer.resolve().text_scale.body()
}

#[test]
fn text_is_the_size_chosen_or_the_systems_of_what_the_pointer_has_it() {
    let pointed = |pointer| PreferenceLayer {
        pointer: Some(pointer),
        ..PreferenceLayer::EMPTY
    };
    let (desktop, phone) = (pointed(MainPointer::Fine), pointed(MainPointer::Coarse));
    assert_eq!([body(desktop), body(phone)], [14, 16]);

    let large = |layer| PreferenceLayer {
        system_text: Some(TextScale::new(1.5)),
        ..layer
    };
    assert_eq!([body(large(desktop)), body(large(phone))], [21, 24]);

    let chosen = PreferenceLayer {
        chosen_text: Some(TextScale::of_body(13.0)),
        ..PreferenceLayer::EMPTY
    };
    for below in [desktop, phone, large(desktop), large(phone)] {
        assert_eq!(body(chosen.over(below)), 13, "a chosen size is the size");
    }

    // What an app is handed is resolved, and is that again wherever it hands it on.
    for layer in [phone, large(phone), chosen.over(phone)] {
        let preferences: Preferences = layer.resolve();
        assert_eq!(PreferenceLayer::from(preferences).resolve(), preferences);
    }
}
