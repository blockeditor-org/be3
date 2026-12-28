use super::*;

const FRAMES: u32 = 10;

/// Apps that need another frame each time they drew one, for themselves or for each other, are
/// asked for one in each frame of the root's and one ahead of the next, however soon they answer.
#[test]
fn an_app_is_asked_for_two_frames_at_most_in_each_of_the_roots() {
    for names in [&["files"][..], &["files", "text"]] {
        let root = Root::new();
        let apps: Vec<Embedded> = (names.iter())
            .map(|name| root.executor.enter(|| running(name, &[1])))
            .collect();
        for app in &apps {
            app.state.borrow_mut().run.pacing = Pacing::default();
            needs_frame(app);
        }
        // Each app that was asked draws, and the next, or itself where it is alone, needs a frame
        // for it, until none was asked.
        let settle = || {
            for _ in 0..10 {
                for (at, app) in apps.iter().enumerate() {
                    if app.state.borrow().run.pacing.in_flight() {
                        presents(app, false);
                        root.needs(&apps[(at + 1) % apps.len()]);
                    }
                }
            }
        };
        for number in 0..FRAMES {
            for app in &apps {
                root.begins(app, NOW + Duration::from_millis(16) * number);
            }
            settle();
            root.ends(true);
            settle();
        }
        for app in &apps {
            let asked = asked_frames(app);
            assert!(asked <= u64::from(2 * FRAMES), "{names:?}: {asked}");
        }
    }
}
