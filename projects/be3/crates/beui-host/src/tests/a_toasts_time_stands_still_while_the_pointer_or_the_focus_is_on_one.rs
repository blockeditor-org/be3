use super::*;
use crate::styled::{Frame, Toasts};

#[test]
fn a_toasts_time_stands_still_while_the_pointer_or_the_focus_is_on_one() {
    let _root = crate::reactive::RootScope::new();
    let gone = create_signal(Vec::<u64>::new());
    let toasts = create_signal(Vec::<Toast>::new());
    let document = build_node(move || {
        let area = NodeRef::new();
        view! {
            <Frame @node_ref=&area>
                <Toasts
                    anchor={area}
                    toasts={toasts}
                    on_dismiss={move |id: u64| {
                        gone.update(|gone| gone.push(id));
                        toasts.update(|toasts| toasts.retain(|toast| toast.id != id));
                    }}
                />
            </Frame>
        }
    });
    let mut harness = Harness::new(document);
    let shown = |id: u64| Toast {
        id,
        message: format!("Moved {id}"),
        actions: vec![ToastAction {
            key: "undo".to_owned(),
            label: "Undo".to_owned(),
        }],
        ..Toast::default()
    };
    let passes = |harness: &mut Harness, time: Duration| {
        harness.advance(time);
        harness.frame(Vec::new());
        harness.settle();
    };
    toasts.set(vec![shown(1), shown(2)]);
    harness.settle();
    let undo = harness.next_rect("toast.2.action.undo").expect("it shows");
    harness.frame(vec![Input::PointerMoved(undo.center())]);
    passes(&mut harness, TOAST_DURATION * 3);
    assert_eq!(
        gone.get_untracked(),
        Vec::<u64>::new(),
        "neither goes as one is pointed at"
    );

    harness.frame(vec![Input::PointerMoved(pos2(2.0, 2.0))]);
    passes(&mut harness, TOAST_DURATION * 3 / 4);
    assert_eq!(
        gone.get_untracked(),
        Vec::<u64>::new(),
        "their time begins again"
    );
    passes(&mut harness, TOAST_DURATION / 2);
    assert_eq!(gone.get_untracked(), [1, 2]);

    toasts.set(vec![shown(3)]);
    harness.settle();
    harness.frame(Vec::new());
    let undo = (harness.document()).find_test_id("toast.3.action.undo");
    for _ in 0..8 {
        if harness.document().input().focused() != undo {
            harness.key(Key::Tab, Modifiers::NONE);
            harness.frame(Vec::new());
        }
    }
    assert_eq!(harness.document().input().focused(), undo);
    passes(&mut harness, TOAST_DURATION * 3);
    assert_eq!(gone.get_untracked(), [1, 2], "one with the focus stays");
}
