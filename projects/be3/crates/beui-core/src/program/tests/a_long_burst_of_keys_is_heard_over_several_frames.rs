use super::*;
use beui_types::{Key, KeyPress};

/// Each key comes with its text and its release, which stay with it, and none is lost.
#[test]
fn a_long_burst_of_keys_is_heard_over_several_frames() {
    let key = |pressed| Event::Key {
        press: KeyPress {
            key: Key::A,
            pressed,
            repeat: false,
            modifiers: Modifiers::NONE,
        },
        evdev: None,
        text: None,
    };
    let typed = KEYS_A_FRAME * 2 + 1;
    let all: Vec<Event> = (0..typed)
        .flat_map(|at| [key(true), Event::Text(at.to_string()), key(false)])
        .collect();
    let mut pending = all.clone();
    let mut heard = Vec::new();
    let mut frames = Vec::new();
    while !pending.is_empty() {
        let batch = next_batch(&mut pending);
        frames.push(batch.len());
        heard.extend(batch);
    }
    assert_eq!(frames, [KEYS_A_FRAME * 3, KEYS_A_FRAME * 3, 3]);
    assert_eq!(heard, all);
}
