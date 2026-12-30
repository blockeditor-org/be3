use super::*;
use crate::drag::Carry;
use crate::unstyled::Window;
use crate::{WindowHandle, WindowId};
use beui::unstyled::{Leaving, drag_board};

#[test]
fn a_carry_whose_first_move_is_in_another_window_was_lifted_in_the_one_it_was_pressed_in() {
    let _root = crate::reactive::RootScope::new();
    let window = WindowId::next();
    let left = create_signal(None::<(WindowId, Pos2, WindowId)>);
    let document = build_node(move || {
        drag_board().on_leave(move |leaving: Leaving| {
            left.set(Some((
                leaving.lifted.window,
                leaving.lifted.pos,
                leaving.at.window,
            )));
            true
        });
        let source = beui::styled::DragSource::new(Func::new(|_: PointerPress| {
            Some(Carry::new(7_u32).leaves_as(Vec::new(), "Seven"))
        }))
        .drag(beui::styled::Drag::new())
        .build();
        view! {
            <List spacing=0.0>
                <Interactive
                    @node_ref={&source.node()}
                    presses={source.presses()}
                    every_sample={source.every_sample()}
                    on_pointer={source.on_pointer()}
                    takes={source.takes_none()}
                >
                    <Frame width=40.0 height=40.0 />
                </Interactive>
                <Window id={window} size={vec2(160.0, 120.0)}>|_: WindowHandle|
                    <Frame />
                </Window>
            </List>
        }
    });
    let mut harness = Harness::hosting_windows(document, VIEWPORT);
    harness.frame(Vec::new());
    for (window, origin) in [(WindowId::MAIN, Pos2::ZERO), (window, pos2(300.0, 0.0))] {
        harness.report_window(crate::WindowReport::Moved { window, origin });
    }
    harness.frame(Vec::new());
    let pressed = pos2(20.0, 20.0);
    harness.frame(vec![
        Input::PointerMoved(pressed),
        Input::PointerButton {
            pos: pressed,
            button: PointerButton::Primary,
            pressed: true,
        },
    ]);
    harness.frame_in(window, vec![Input::PointerMoved(pos2(70.0, 60.0))]);
    assert_eq!(
        left.get_untracked(),
        Some((WindowId::MAIN, pressed, window)),
        "it leaves from where it was pressed, for where it is"
    );
}
