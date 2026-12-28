use std::sync::atomic::{AtomicUsize, Ordering};

use super::*;
use crate::{ONBOARDING_LAYER, ONBOARDING_SURFACE};

/// A block stack that does not start (its module does not load, or it stops as it starts) is not
/// started again and again behind a loader: the root says so, with the reason, and tries again as
/// the person asks.
#[test]
fn a_root_whose_stack_does_not_start_says_so_until_it_does() {
    let reads = Arc::new(AtomicUsize::new(0));
    let mut root = embedding_beside({
        let reads = Arc::clone(&reads);
        move |path: &str| {
            shipped_with_stack(path, || {
                reads.fetch_add(1, Ordering::Relaxed);
                Err("the disk does not answer".to_owned())
            })
        }
    });
    let mut time = 1;
    until(&mut root, &mut time, Vec::new(), "the page shows", |done| {
        layer_of(done, ONBOARDING_LAYER).is_some()
    });
    beui_paint_snapshot::assert_painting(
        "a_root_whose_stack_does_not_start_says_so_until_it_does",
        painting_of(&mut root, &mut time, ONBOARDING_SURFACE),
    );
    let tried = reads.load(Ordering::Relaxed);
    for _ in 0..30 {
        time += 1_000_000_000;
        step(&mut root, time);
    }
    assert_eq!(reads.load(Ordering::Relaxed), tried, "unasked, it waits");
    hand(&mut root, &mut time, click(TRY_AGAIN));
    until(&mut root, &mut time, Vec::new(), "it tries again", |_| {
        reads.load(Ordering::Relaxed) > tried
    });
}
