use super::*;

/// Two windows draw on one device, each to a surface the system takes back by itself: an activity
/// stopped while the one beside it draws on.
#[test]
fn a_surface_taken_back_disturbs_no_other() {
    let window = || {
        let (touches, lease) = (Touches::default(), SurfaceLease::new());
        let inner = Box::new(Counting(touches.clone()));
        let renderer = Leased::over(inner, lease.clone(), lease.current());
        (renderer, lease, touches)
    };
    let (mut stays, _lease, drawn) = window();
    let (mut goes, taken_back, gone) = window();
    let draw = |renderer: &mut Leased| renderer.present(Color32::BLACK);
    draw(&mut stays);
    draw(&mut goes);
    assert_eq!(
        (drawn.take(), gone.take()),
        (vec!["present"], vec!["present"])
    );

    std::thread::scope(|threads| {
        threads.spawn(|| taken_back.revoke());
    });
    for renderer in [&mut stays, &mut goes] {
        renderer.resize(20, 20);
        draw(renderer);
    }
    assert_eq!(drawn.take(), ["resize", "present"]);
    assert_eq!(gone.take(), [""; 0]);
}
