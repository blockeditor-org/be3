use super::*;

/// Two monitors with one serial are each known by their connector too, once both are there.
#[test]
fn a_monitor_whose_twin_is_plugged_in_is_set_up_again_under_its_own_name() {
    let twin = |connector, name, width| Plugged {
        identity: Some(crate::modes::Identity {
            make: "DEL".to_owned(),
            model: "TWIN".to_owned(),
            serial: "1".to_owned(),
            name: None,
        }),
        ..display(connector, name, width)
    };
    let (first, second) = (twin(1, "A", 32), twin(2, "B", 48));
    let mut rig = Rig::new(vec![first.clone()]);
    rig.shows(&[("A", Some(RED))]);
    assert_eq!(rig.desk.borrow().lit, ["A"]);

    rig.plug(vec![first, second]);
    rig.shows(&[("A", Some(RED)), ("B", Some(GREEN))]);
    assert_eq!(rig.desk.borrow().lit, ["A", "A", "B"]);
}
