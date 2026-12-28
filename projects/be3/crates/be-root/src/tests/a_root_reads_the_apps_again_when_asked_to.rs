use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use super::*;
use crate::ONBOARDING_SURFACE;

/// A root that cannot read which apps are staged says so, and reads them again when the person
/// presses Try again.
#[test]
fn a_root_reads_the_apps_again_when_asked_to() {
    let readable = Arc::new(AtomicBool::new(false));
    let reads = Arc::new(AtomicUsize::new(0));
    let mut root = embedding_beside({
        let (readable, reads) = (Arc::clone(&readable), Arc::clone(&reads));
        move |path: &str| {
            if path == be_sdk_manifest::staged::INDEX {
                reads.fetch_add(1, Ordering::Relaxed);
                if !readable.load(Ordering::Relaxed) {
                    return Err("the connection was lost".to_owned());
                }
            }
            shipped(path)
        }
    });
    let mut time = 1;
    for _ in 0..8 {
        time += 100_000_000;
        step(&mut root, time);
    }
    beui_paint_snapshot::assert_painting(
        "a_root_that_cannot_read_its_apps_offers_to_try_again",
        painting_of(&mut root, &mut time, ONBOARDING_SURFACE),
    );
    let tried = reads.load(Ordering::Relaxed);
    readable.store(true, Ordering::Relaxed);
    hand(&mut root, &mut time, click(TRY_AGAIN));
    assert_eq!(
        reads.load(Ordering::Relaxed),
        tried + 1,
        "it reads them again"
    );
}
