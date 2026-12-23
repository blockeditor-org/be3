use super::*;

#[test]
fn a_hidden_editor_is_painted_only_once_it_is_shown() {
    let mut rig = Rig::new(Some(space()));
    rig.requests[0].shown.hidden = true;
    let painted = |rig: &mut Rig| {
        let (_, presented) = rig.draw_and_present();
        presented.presented.is_some()
    };
    assert!(!painted(&mut rig), "nothing shows it");
    rig.requests[0].shown.hidden = false;
    assert!(painted(&mut rig), "shown, it is painted at once");
}
