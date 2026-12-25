use super::*;

/// The compositor's every frame shows its pictures: were each news, two roots that both draw as
/// the other does would never come to rest.
#[test]
fn showing_a_root_the_pictures_it_has_owes_no_frame() {
    let host = Host::start();
    let picture = host.show();
    host.ask(Duration::ZERO, Pace::Own(Some(Duration::ZERO)));
    while host.space.busy() {
        host.space.take().expect("it draws");
        // Its thread says each time it is done with a frame, whether or not it tells the host.
        let state = host.space.shared.state();
        drop(
            host.space
                .shared
                .changed
                .wait_timeout_while(state, PATIENT, |state| {
                    state.taken.drawn.is_none() && (state.owed || state.drawing)
                }),
        );
    }
    host.space.show(vec![shown(Some(IMAGE))], Vec::new());
    host.ask(Duration::from_secs(1), Pace::Own(None));
    assert!(!host.space.busy(), "it has them already");
    drop(picture);
}
