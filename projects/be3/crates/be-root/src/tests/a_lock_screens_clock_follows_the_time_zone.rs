use be_wasm_root_api::LockState;

use super::*;
use crate::LOCK_SURFACE;

/// At once, not as the next minute starts.
#[test]
fn a_lock_screens_clock_follows_the_time_zone() {
    let mut root = embedding();
    step(&mut root, 0);
    root.show_lock(LockState {
        generation: 0,
        available: true,
        locked: true,
        checking: false,
        refused: None,
        user: "Ada Lovelace".to_owned(),
        power: Vec::new(),
        retry_at: None,
    });
    let mut time = NO_SESSION;
    let at_utc = painting_of(&mut root, &mut time, LOCK_SURFACE);
    let mut painted = |utc_offset: i32| {
        let mut painting = None;
        for _ in 0..3 {
            time += 1;
            let request = FrameRequest {
                utc_offset,
                ..request(time)
            };
            let painted = own_paintings_of(&mut root, request);
            painting = painted
                .into_iter()
                .find(|(id, _)| *id == u64::from(LOCK_SURFACE))
                .map(|(_, painting)| painting);
        }
        painting.expect("the root paints its lock screen")
    };
    assert!(painted(2 * 60 * 60) != at_utc, "two hours on");
    assert!(painted(0) == at_utc, "and back");
}
