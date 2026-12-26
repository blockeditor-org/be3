use std::rc::Rc;

use beui_core::display::{Display, Layer};
use beui_core::rescaled::Rescaled;

use super::*;
use crate::primitives::*;
use crate::reactive::*;

/// Every display of `layers`, and those they hold.
fn displays(layers: &[Layer]) -> Vec<Rc<Display>> {
    let mut left: Vec<Rc<Display>> = Vec::new();
    for layer in layers {
        match layer {
            Layer::Shape(_) => {}
            Layer::Display(_, display) => left.push(Rc::clone(display)),
            Layer::Group(_, inner) => left.extend(displays(inner)),
        }
    }
    let mut all = Vec::new();
    while let Some(display) = left.pop() {
        left.extend(
            display
                .children()
                .into_iter()
                .map(|(_, _, child)| Rc::clone(child)),
        );
        all.push(display);
    }
    all
}

/// Runs a frame, and answers its displays at twice the scale it is laid out at.
fn drawn(harness: &mut Harness, rescaled: &mut Rescaled) -> Vec<Rc<Display>> {
    let output = harness.frame(Vec::new());
    let main = &output.windows[0];
    let scale = main.pixels_per_point * 2.0;
    let shown = rescaled.output(main, scale, harness.context());
    displays(&shown.layers)
}

#[test]
fn what_a_frame_left_as_it_was_is_not_drawn_anew_at_another_scale() {
    const ROWS: usize = 50;
    let _root = crate::reactive::RootScope::new();
    let name = create_signal("first".to_owned());
    let document = build_node(move || {
        view! {
            <List spacing=0.0>
                <Frame>
                    <Text>{name}</Text>
                </Frame>
                <ForEach value={move || (0..ROWS).collect::<Vec<_>>()}>|row: usize|
                    <Frame>
                        <Text>{format!("row {row}")}</Text>
                    </Frame>
                </ForEach>
            </List>
        }
    });
    let mut harness = Harness::sized(document, vec2(300.0, 2000.0));
    let mut rescaled = Rescaled::default();
    let mut before = drawn(&mut harness, &mut rescaled);
    assert!(before.len() > ROWS);
    // Several in a row: what the first left as it was is still held in the ones after.
    for renamed in ["second", "third", "fourth"] {
        name.set(renamed.to_owned());
        let after = drawn(&mut harness, &mut rescaled);
        let kept = |display: &Rc<Display>| before.iter().any(|held| Rc::ptr_eq(held, display));
        let anew = after.iter().filter(|display| !kept(display)).count();
        assert!((1..10).contains(&anew), "{anew} drawn anew for {renamed}");
        before = after;
    }
}
