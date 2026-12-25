use super::*;
use crate::primitives::*;
use crate::reactive::*;
use crate::unstyled::{Button, TOOLTIP_DELAY, Tooltip, TooltipHandle};

#[test]
fn a_tooltip_the_pointer_left_before_it_was_due_never_shows_however_late_the_frame() {
    let _root = crate::reactive::RootScope::new();
    let hinted = NodeRef::new();
    let shown = create_signal(0);
    let document = build_node(move || {
        view! {
            <List spacing=0.0>
                <Tooltip
                    label="Says more"
                    face={move |handle: TooltipHandle| {
                        shown.update(|shown| *shown += 1);
                        view! {
                            <Text>{handle.label}</Text>
                        }
                    }}
                >
                    <Button @node_ref=&hinted>
                        <Text>"hinted"</Text>
                    </Button>
                </Tooltip>
                <ListItem grow=1.0>
                    <Frame />
                </ListItem>
            </List>
        }
    });
    let hinted = hinted.get();
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    let on = harness.center(hinted);
    let off = pos2(on.x, harness.rect(hinted).bottom() + 100.0);
    let late = TOOLTIP_DELAY * 2;

    harness.frame(vec![Input::PointerMoved(on)]);
    harness.late_frame(
        late,
        [
            (Duration::from_millis(50), Input::PointerMoved(off)),
            (
                Duration::from_millis(600),
                Input::PointerMoved(off + vec2(1.0, 0.0)),
            ),
        ],
    );
    harness.settle();
    assert_eq!(shown.get_untracked(), 0, "the pointer only passed over it");

    harness.frame(vec![Input::PointerMoved(on)]);
    harness.late_frame(late, []);
    harness.settle();
    assert_eq!(shown.get_untracked(), 1, "the pointer stayed on it");
}
