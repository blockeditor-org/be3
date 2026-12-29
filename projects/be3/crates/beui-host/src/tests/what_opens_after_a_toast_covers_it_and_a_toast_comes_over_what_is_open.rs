use super::*;
use crate::primitives::Frame;
use crate::reactive::*;
use crate::styled::{Button, Detent, List, ModalSheet, Space, Toast, ToastAction, Toasts};

fn toast(id: u64) -> Toast {
    Toast {
        id,
        message: format!("toast {id}"),
        actions: vec![ToastAction {
            key: "undo".to_owned(),
            label: "Undo".to_owned(),
        }],
        sticky: true,
        ..Toast::default()
    }
}

fn press(harness: &mut Harness, pos: Pos2) {
    harness.frame(vec![Input::PointerMoved(pos)]);
    for pressed in [true, false] {
        harness.frame(vec![Input::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
        }]);
    }
}

/// The order it is drawn in is the one it is pressed in, where the sheet is drawn by the window
/// and where the sheet leaves it for a layer over it.
#[test]
fn what_opens_after_a_toast_covers_it_and_a_toast_comes_over_what_is_open() {
    for leaves in [false, true] {
        let _root = RootScope::new();
        let heard = create_signal(Vec::<String>::new());
        let open = create_signal(false);
        let toasts = create_signal(vec![toast(1)]);
        let document = build_node(move || {
            let area = NodeRef::new();
            view! {
                <Frame @node_ref=&area width=400.0 height=300.0>
                    <List spacing=Space::None>
                        <Toasts
                            anchor={area}
                            toasts={toasts}
                            on_dismiss={|_: u64| {}}
                            on_action={move |(id, key): (u64, String)| {
                                heard.update(|heard| heard.push(format!("{id} {key}")))
                            }}
                            on_activate={|_: u64| {}}
                        />
                        <ModalSheet
                            open={open}
                            detent=Detent::Fit
                            on_dismiss={move || open.set(false)}
                        >
                            <List spacing=Space::None>
                                <Button
                                    @test_id="row"
                                    label="Row"
                                    on_click={move || heard.update(|heard| heard.push("row".to_owned()))}
                                />
                                <Frame height=150.0 />
                            </List>
                        </ModalSheet>
                    </List>
                </Frame>
            }
        });
        let size = vec2(400.0, 300.0);
        let mut harness = Harness::sized(document, size);
        let space = crate::LayerSpace {
            to_host: crate::HostTransform {
                origin: Pos2::ZERO,
                scale: Vec2::splat(1.0),
            },
            bounds: Rect::from_min_size(Pos2::ZERO, size),
            insets: Default::default(),
            covered: false,
            effect: None,
        };
        let space = leaves.then_some(space);
        (harness.context().windows()).set_layer_space(WindowId::MAIN, space);
        harness.settle();
        let undo = |harness: &Harness, id: u64| {
            let undo = harness.test_ids().rect(&format!("toast.{id}.action.undo"));
            undo.expect("the toast is laid out").center()
        };

        let covered = undo(&harness, 1);
        open.set(true);
        harness.settle();
        press(&mut harness, covered);
        harness.settle();
        assert!(
            heard.get_untracked().is_empty(),
            "a toast beneath the sheet takes no press: {:?}",
            heard.get_untracked()
        );
        assert!(open.get_untracked(), "the press landed on the sheet");
        let layers = harness.document().escaped_layers();
        assert_eq!(
            layers.len(),
            usize::from(leaves),
            "only the sheet leaves the window"
        );

        toasts.update(|toasts| toasts.push(toast(2)));
        harness.settle();
        let layers = harness.document().escaped_layers();
        assert_eq!(
            layers
                .last()
                .map(|layer| layer.placement == LayerPlacement::Edge(LayerEdge::Bottom)),
            leaves.then_some(false),
            "the toasts are drawn over the sheet"
        );
        let shown = undo(&harness, 2);
        press(&mut harness, shown);
        harness.settle();
        assert_eq!(heard.get_untracked(), ["2 undo"]);
        assert!(
            open.get_untracked(),
            "a press on a toast is none beside the sheet"
        );
    }
}
