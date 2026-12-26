use super::*;
use crate::styled::Toasts;

#[test]
fn a_toast_on_its_way_off_takes_no_press() {
    let _root = crate::reactive::RootScope::new();
    let pressed = create_signal(0);
    let toasts = create_signal(vec![Toast {
        id: 1,
        message: "Saved".to_owned(),
        ..Toast::default()
    }]);
    let document = build_node(move || {
        let area = NodeRef::new();
        let press =
            unstyled::Press::new().on_click(move || pressed.update(|pressed| *pressed += 1));
        view! {
            <Interactive presses={press.presses()} on_pointer={press.on_pointer()}>
                <Frame @node_ref=&area width={VIEWPORT.x} height={VIEWPORT.y}>
                    <Toasts
                        anchor={area}
                        toasts={toasts}
                        on_dismiss={move |_: u64| toasts.set(Vec::new())}
                    />
                </Frame>
            </Interactive>
        }
    });
    let mut harness = Harness::new(document);
    harness.settle();
    harness.frame(Vec::new());
    let toast = harness.test_ids().rect("toast.1").expect("it shows");
    harness.click(toast.center());
    assert_eq!(pressed.get_untracked(), 0, "it is pressed itself");
    toasts.set(Vec::new());
    harness.frame(Vec::new());
    assert!(
        harness.document().find_test_id("toast.1").is_some(),
        "it slides off"
    );
    harness.click(toast.center());
    assert_eq!(pressed.get_untracked(), 1);
}
