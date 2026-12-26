use super::*;

#[test]
fn an_inert_frame_leaves_its_presses_to_what_lies_beneath_it() {
    let _root = crate::reactive::RootScope::new();
    let inert = create_signal(true);
    let pressed = create_signal(Vec::new());
    let press = move |name: &'static str| {
        let press =
            unstyled::Press::new().on_click(move || pressed.update(|pressed| pressed.push(name)));
        view! {
            <Interactive presses={press.presses()} on_pointer={press.on_pointer()}>
                <Frame />
            </Interactive>
        }
    };
    let document = build_node(move || {
        view! {
            <Layers>
                {press("beneath")}
                <Frame inert>{press("above")}</Frame>
            </Layers>
        }
    });
    let mut harness = Harness::sized(document, VIEWPORT);
    harness.settle();
    harness.click(Pos2::ZERO + VIEWPORT / 2.0);
    inert.set(false);
    harness.frame(Vec::new());
    harness.click(Pos2::ZERO + VIEWPORT / 2.0);
    assert_eq!(pressed.get_untracked(), ["beneath", "above"]);
}
