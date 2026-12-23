use super::*;

#[test]
fn a_program_that_exits_or_panics_lets_go_of_the_displays() {
    let ended = |tell: fn(&mut Asked)| {
        let mut rig = Rig::new(vec![display(1, "A", 32)]);
        rig.shows(&[("A", Some(RED))]);
        tell(&mut rig.asked.borrow_mut());
        rig.asked.borrow().waker.as_ref().expect("resumed").wake();
        let ended = run_out(rig.event_loop, rig.session);
        assert_eq!(rig.desk.borrow().shown, [], "the display is let go of");
        ended.map_err(|error| error.to_string())
    };
    assert_eq!(ended(|asked| asked.exits = true), Ok(()));
    let why = ended(|asked| asked.panics = true).expect_err("it panicked");
    assert!(why.contains("the program was told to panic"), "{why}");
}
