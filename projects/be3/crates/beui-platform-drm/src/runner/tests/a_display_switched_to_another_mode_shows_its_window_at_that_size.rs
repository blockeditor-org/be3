use super::*;

#[test]
fn a_display_switched_to_another_mode_shows_its_window_at_that_size() {
    let mut plugged = display(1, "A", 32);
    let mut wider = plugged.modes[0].clone();
    wider.preferred = false;
    wider.mode.width = 64;
    let wide = wider.mode;
    plugged.modes.push(wider);
    let mut rig = Rig::new(vec![plugged]);
    rig.shows(&[("A", Some(RED))]);
    let size = |rig: &Rig| rig.session.seat.displays.displays()[0].size.x;
    let switch = |rig: &mut Rig, mode: Option<DisplayMode>| {
        let id = rig.session.outputs.borrow().outputs[0].id().to_owned();
        rig.session.seat.display.set(DisplayConfig {
            displays: vec![DisplaySetup {
                id,
                mode,
                ..DisplaySetup::default()
            }],
            ..DisplayConfig::default()
        });
    };

    switch(&mut rig, Some(wide));
    rig.fill(BLUE);
    // The pixel at the far corner is the wider picture's.
    rig.shows(&[("A", Some(BLUE))]);
    assert_eq!(size(&rig), 64.0);

    rig.desk.borrow_mut().stuck = Some("A".to_owned());
    switch(&mut rig, None);
    rig.session.idle();
    assert_eq!(
        size(&rig),
        64.0,
        "one that will not switch goes on as it was"
    );
}
