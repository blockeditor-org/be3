use super::*;

#[test]
fn an_app_asked_to_put_away_takes_in_what_was_typed_and_paints_it_in_its_next_frame() {
    let mut rig = Rig::new(Some(space()));
    rig.draw();
    let heard = |rig: &Rig| rig.shared.seen.borrow().heard.len();
    let ran = |rig: &Rig| rig.shared.seen.borrow().spaces.len();
    let (heard_before, ran_before) = (heard(&rig), ran(&rig));
    let mut batch = be_sdk_api::InputBatch::new(SCREEN, false);
    batch.push(TimedInput::from(be_sdk_api::Input::Text("a".to_owned())));
    rig.screens
        .deliver(Delivery::Input(be_sdk_api::AppInput::Batch(batch)));
    rig.surfaces.take_in(&mut rig.screens);
    assert_eq!(heard(&rig), heard_before + 1);
    assert_eq!(ran(&rig), ran_before + 1, "a frame took it in");
    let (_, presented) = rig.draw_and_present();
    assert!(presented.presented.is_some(), "the next frame paints it");
}
