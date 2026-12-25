use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use be_lib_window_system::app::{Setup, Waker};

use super::*;
use crate::present::create_offscreen;

/// The window's frame that finds the device lost opens another, and an idle window draws none
/// unless it is woken. A program set up on a device lost already is woken too.
#[test]
fn a_gpu_lost_between_frames_wakes_the_window_for_one() {
    let gpu = pollster::block_on(create_offscreen(FORMAT, Default::default()))
        .expect("no graphics adapter is available");
    let woken = Arc::new(AtomicUsize::new(0));
    let waker = Waker::new({
        let woken = Arc::clone(&woken);
        move || {
            woken.fetch_add(1, Ordering::SeqCst);
        }
    });
    gpu.provide(&mut Setup::new(waker.clone()));
    assert_eq!(woken.load(Ordering::SeqCst), 0);
    gpu.device.destroy();
    let _ = gpu.device.poll(wgpu::PollType::wait_indefinitely());
    assert_eq!(woken.load(Ordering::SeqCst), 1);
    gpu.provide(&mut Setup::new(waker));
    assert_eq!(woken.load(Ordering::SeqCst), 2);
}
