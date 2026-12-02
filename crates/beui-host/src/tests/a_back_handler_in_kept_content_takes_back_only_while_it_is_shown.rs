use super::*;
use crate::primitives::*;
use crate::reactive::*;
use beui::input::BackGesture;

#[component]
fn Holder(heard: Signal<u32>) -> NodeId {
    crate::unstyled::on_back(true, move |gesture: BackGesture| {
        if gesture == BackGesture::Invoked {
            heard.update(|heard| *heard += 1);
        }
    });
    view! {
        <Frame width=40.0 height=30.0 />
    }
}

#[test]
fn a_back_handler_in_kept_content_takes_back_only_while_it_is_shown() {
    let _root = crate::reactive::RootScope::new();
    let open = create_signal(true);
    let heard = create_signal(0_u32);
    // A collapsible section's body, kept while it is collapsed, as a `Disclosure` keeps it.
    let document = build_node(move || {
        view! {
            <List spacing=0.0>
                <KeepAlive>
                    <Show value={open}>
                        <Kept>
                            <Holder heard />
                        </Kept>
                    </Show>
                </KeepAlive>
            </List>
        }
    });
    let mut harness = Harness::new(document);
    let handles_back = |harness: &mut Harness| {
        harness
            .frame(Vec::new())
            .main()
            .window
            .requests
            .handles_back
    };
    assert!(handles_back(&mut harness), "shown, it takes back");

    open.set(false);
    assert!(
        !handles_back(&mut harness),
        "hidden, back is left to the platform"
    );
    harness.frame(vec![Input::Back(BackGesture::Invoked)]);
    assert_eq!(heard.get_untracked(), 0, "and it hears nothing");

    open.set(true);
    assert!(
        handles_back(&mut harness),
        "shown again, it takes back again"
    );
    harness.frame(vec![Input::Back(BackGesture::Invoked)]);
    assert_eq!(heard.get_untracked(), 1);
}
