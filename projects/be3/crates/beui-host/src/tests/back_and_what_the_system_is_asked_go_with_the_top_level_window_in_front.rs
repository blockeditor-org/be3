use super::*;
use crate::native::testing::{Showing, Stepped};
use crate::reactive::*;
use crate::top_level_placement;
use crate::unstyled::Window;
use crate::{BackGesture, WindowHandle, WindowId, WindowPlacement};
use be_lib_window_system::window::WindowSize;

/// A phone tells each of a program's top-level windows of a back gesture in that window, asking
/// beforehand whether the program takes it. What is in a window takes its back, and no other's;
/// what nothing in it takes is left to the system, which closes the window.
#[test]
fn back_and_what_the_system_is_asked_go_with_the_top_level_window_in_front() {
    let _root = RootScope::new();
    let window = WindowId::next();
    let heard = create_signal(Vec::new());
    let hear = move |name: &'static str| {
        move |gesture: BackGesture| {
            if gesture == BackGesture::Invoked {
                heard.update(|heard| heard.push(name));
            }
        }
    };
    let opened_within = create_signal(false);
    let document = build_node(move || {
        beui::styled::on_back(true, hear("main"));
        let top_level = top_level_placement();
        view! {
            <Frame width={300.0} height={200.0}>
                <Window
                    id={window}
                    size={vec2(10.0, 10.0)}
                    placement={move || top_level.get().unwrap_or(WindowPlacement::AtPointer)}
                >|_: WindowHandle|
                    <Window
                        size={vec2(80.0, 60.0)}
                        open={opened_within}
                        blocks=true
                        on_dismiss={move |_| {
                            heard.update(|heard| heard.push("within"));
                            opened_within.set(false);
                        }}
                    >|_: WindowHandle|
                        <Text>"Within the window"</Text>
                    </Window>
                </Window>
            </Frame>
        }
    });
    let mut stepped = Stepped::with_top_levels(
        context(),
        Showing(document),
        WindowSize {
            size: vec2(300.0, 200.0),
            scale: 1.0,
        },
    );
    let settle = |stepped: &mut Stepped| {
        for _ in 0..3 {
            stepped.frame(Vec::new());
        }
    };
    let handles_back = |stepped: &mut Stepped| {
        let windows = stepped.runner().windows().iter();
        windows
            .map(|window| window.state.requests.handles_back)
            .collect::<Vec<_>>()
    };
    let back = |stepped: &mut Stepped| {
        stepped.frame(vec![Input::Back(BackGesture::Invoked)]);
        settle(stepped);
        heard.update(std::mem::take)
    };
    settle(&mut stepped);
    assert_eq!(handles_back(&mut stepped), [false, false]);
    assert_eq!(back(&mut stepped), [""; 0], "the system closes the window");

    opened_within.set(true);
    settle(&mut stepped);
    assert_eq!(handles_back(&mut stepped), [false, true]);
    assert_eq!(back(&mut stepped), ["within"]);
    assert_eq!(handles_back(&mut stepped), [false, false]);

    opened_within.set(true);
    settle(&mut stepped);
    stepped.simulate(|system, app| system.focus(app, WindowId::MAIN));
    settle(&mut stepped);
    assert_eq!(handles_back(&mut stepped), [true, false]);
    assert_eq!(back(&mut stepped), ["main"]);
    assert!(
        opened_within.get_untracked(),
        "the other window keeps what is open in it"
    );
}
