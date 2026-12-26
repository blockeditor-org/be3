use beui::HostTransform;
use beui::layer::{OverlayAnchor, Placement};
use beui_core::program::accessibility_dump::AccessibilityDump;

use super::*;
use crate::primitives::*;
use crate::reactive::*;

const ROWS: usize = 200;
const ITEMS: usize = 5;

/// Runs a frame, and answers how many nodes it sent the window's tree and the escaped layer's.
fn sent(harness: &mut Harness, held: &mut [AccessibilityDump; 2]) -> [usize; 2] {
    let output = harness.frame(Vec::new());
    let layers = harness.document().escaped_layers();
    let layer = layers.first().and_then(|layer| {
        let whole = HostTransform {
            origin: Pos2::ZERO,
            scale: Vec2::splat(1.0),
        };
        output.escaped_accessibility_tree(layer.id, VIEWPORT, Pos2::ZERO, whole)
    });
    let window = match layer.is_some() {
        true => output.window_accessibility_tree(WindowId::MAIN, "Test", VIEWPORT),
        false => output.accessibility_tree("Test", VIEWPORT),
    };
    let trees = [Some(window), layer];
    let mut sent = [0, 0];
    for (at, tree) in trees.into_iter().enumerate() {
        if let Some(tree) = tree {
            sent[at] = tree.nodes.len();
            held[at].update(tree);
        }
    }
    sent
}

/// The menu has the focus, which goes with it. It is held by a scrolled list, whose contents are a node of their own in the tree.
#[test]
fn an_open_menu_that_starts_or_stops_escaping_is_all_a_reader_is_told_of() {
    let _root = crate::reactive::RootScope::new();
    let document = build_node(move || {
        view! {
            <Scroll>
                <List spacing=0.0>
                    <ForEach value={move || (0..ROWS).collect::<Vec<_>>()}>|row: usize|
                        <Text>{format!("row {row}")}</Text>
                    </ForEach>
                    <Overlay
                        anchor=OverlayAnchor::Point(pos2(40.0, 70.0))
                        placement=Placement::BELOW_START
                        open=true
                    >
                        <Frame @test_id="menu" width=80.0 height=100.0>
                            <List spacing=0.0>
                                <ForEach
                                    value={move || (0..ITEMS).collect::<Vec<_>>()}
                                >|item: usize|
                                    <Text>{format!("item {item}")}</Text>
                                </ForEach>
                                <Button on_click={|| {}}>
                                    <Text>"Chosen"</Text>
                                </Button>
                            </List>
                        </Frame>
                    </Overlay>
                </List>
            </Scroll>
        }
    });
    let mut harness = Harness::new(document);
    harness.key(Key::Tab, Modifiers::NONE);
    let mut held = [AccessibilityDump::new(), AccessibilityDump::new()];
    harness.context().accessibility().reset();
    let [whole, _] = sent(&mut harness, &mut held);
    assert!(whole > ROWS, "told whole at first: {whole}");
    let shows = |held: &[AccessibilityDump; 2]| {
        [0, 1].map(|at| held[at].rendered().test_ids().rect("menu").is_some())
    };
    assert_eq!(shows(&held), [true, false]);
    let focused = |held: &AccessibilityDump| {
        let rendered = held.rendered();
        let mut lines = rendered.text().lines();
        lines.any(|line| line.contains("Button focused"))
    };
    assert!(focused(&held[0]), "{}", held[0].rendered().text());

    for _ in 0..2 {
        let windows = harness.context().windows();
        windows.set_layer_space(WindowId::MAIN, Some(LAYER_SPACE));
        let [window, layer] = sent(&mut harness, &mut held);
        assert!(window <= 5, "the list that holds it: {window}");
        assert!(layer > ITEMS && layer < ITEMS + 10, "the menu: {layer}");
        assert_eq!(shows(&held), [false, true]);
        assert!(focused(&held[1]), "{}", held[1].rendered().text());

        let windows = harness.context().windows();
        windows.set_layer_space(WindowId::MAIN, None);
        let [window, _] = sent(&mut harness, &mut held);
        assert!(window < ITEMS + 10, "the menu, back: {window}");
        held[1] = AccessibilityDump::new();
        assert!(shows(&held)[0]);
        assert!(focused(&held[0]), "{}", held[0].rendered().text());
    }

    let followed = held[0].rendered().text().to_owned();
    harness.context().accessibility().reset();
    held = [AccessibilityDump::new(), AccessibilityDump::new()];
    sent(&mut harness, &mut held);
    assert_eq!(followed, held[0].rendered().text(), "as told whole");
}
