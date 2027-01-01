use super::phone::Phone;
use super::*;
use crate::native::testing::{Showing, Stepped};
use crate::reactive::*;
use crate::top_level_placement;
use crate::unstyled::Window;
use crate::{WindowHandle, WindowId, WindowPlacement};
use be_lib_window_system::app::{AccessibilityRequest, App};

/// A screen reader listening to one window is told of that one alone, and a window is brought
/// before the person by itself.
#[test]
fn each_top_level_window_is_raised_and_described_by_itself() {
    let _root = RootScope::new();
    let window = WindowId::next();
    let layer = NodeRef::new();
    let raise = create_signal(0);
    let counted = create_signal(0);
    let document = build_node(move || {
        let top_level = top_level_placement();
        create_effect(move || {
            if raise.get() > 0 {
                layer.get().raise_overlay();
            }
        });
        view! {
            <List spacing=0.0>
                <Text>"In the main window"</Text>
                <Window
                    @node_ref=&layer
                    id={window}
                    size={vec2(10.0, 10.0)}
                    placement={move || top_level.get().unwrap_or(WindowPlacement::AtPointer)}
                >|_: WindowHandle|
                    <Text>{create_memo(move || format!("In the other, {}", counted.get()))}</Text>
                </Window>
            </List>
        }
    });
    let phone = Phone::default();
    let (raised, described) = (phone.raised, phone.described);
    let mut stepped = Stepped::on(
        context(),
        Showing(document),
        vec2(300.0, 200.0),
        phone,
    );
    let settle = |stepped: &mut Stepped| {
        for _ in 0..3 {
            stepped.frame(Vec::new());
        }
        described.update(std::mem::take)
    };
    assert_eq!(settle(&mut stepped), []);
    let listen = |stepped: &mut Stepped, window, request| {
        App::accessibility(stepped.runner(), window, request);
    };

    listen(&mut stepped, window, AccessibilityRequest::InitialTree);
    let told = |text: &str| (window, vec![text.to_owned()]);
    assert_eq!(settle(&mut stepped), [told("In the other, 0")]);
    counted.set(1);
    assert_eq!(settle(&mut stepped), [told("In the other, 1")]);

    listen(&mut stepped, window, AccessibilityRequest::Deactivated);
    listen(
        &mut stepped,
        WindowId::MAIN,
        AccessibilityRequest::InitialTree,
    );
    counted.set(2);
    assert_eq!(
        settle(&mut stepped),
        [(WindowId::MAIN, vec!["In the main window".to_owned()])]
    );

    raise.set(1);
    settle(&mut stepped);
    assert_eq!(raised.get_untracked(), [window]);
}
