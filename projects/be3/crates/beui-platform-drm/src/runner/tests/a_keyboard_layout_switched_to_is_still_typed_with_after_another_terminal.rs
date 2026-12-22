use super::*;

const KEY_Y: u32 = 21;

#[test]
fn a_keyboard_layout_switched_to_is_still_typed_with_after_another_terminal() {
    let mut rig = Rig::new(vec![display(1, "A", 32)]);
    rig.shows(&[("A", Some(RED))]);
    let typed = |rig: &mut Rig| {
        rig.session.key(KEY_Y, true);
        rig.session.key(KEY_Y, false);
        let heard = std::mem::take(&mut rig.asked.borrow_mut().heard);
        heard.into_iter().find_map(|(_, input)| match input {
            Input::Key(stroke) => stroke.text,
            _ => None,
        })
    };

    rig.session.seat.input.set(InputConfig {
        keyboard: KeyboardConfig {
            layout: "us,de".to_owned(),
            ..KeyboardConfig::default()
        },
        ..InputConfig::default()
    });
    rig.session.seat.input.set_layout(1);
    rig.session.idle();
    assert_eq!(typed(&mut rig).as_deref(), Some("z"));

    rig.session.seat_event(SessionEvent::PauseSession);
    rig.session.seat_event(SessionEvent::ActivateSession);
    assert_eq!(typed(&mut rig).as_deref(), Some("z"));
}
