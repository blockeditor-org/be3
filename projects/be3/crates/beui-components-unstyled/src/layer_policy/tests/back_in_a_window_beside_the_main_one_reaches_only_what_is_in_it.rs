use super::*;

/// Back in a top-level window goes to the layers and handlers in it. What nothing in it takes is the
/// platform's, whatever in another window would take it.
#[test]
fn back_in_a_window_beside_the_main_one_reaches_only_what_is_in_it() {
    let at = |reach, facts| LayerFacts { reach, ..facts };
    let elsewhere = LayerFacts {
        back_handler: Some(1),
        ..base()
    };
    let window = at(BackReach::Window, layer(0, LayerPolicy::Pass, true));
    let inside = layer(1, LayerPolicy::Pass, true);
    let another = at(BackReach::Elsewhere, layer(0, LayerPolicy::BlocksAll, true));
    let back = |layers: &[LayerFacts]| targets(&LayerEvent::Back, layers);

    assert_eq!(
        back(&[elsewhere, window, inside, another]),
        [Target::Layer(2)]
    );
    assert_eq!(back(&[elsewhere, window, another]), []);
    let steps = LayerFacts {
        back_handler: Some(2),
        ..window
    };
    assert_eq!(back(&[elsewhere, steps, another]), [Target::Handler(2)]);
}
