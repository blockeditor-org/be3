use std::sync::Barrier;
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::webgpu::Kinds;

#[test]
fn a_pipeline_whose_maker_panics_is_made_by_the_one_waiting_for_it() {
    let (device, _queue) = wgpu::Device::noop(&wgpu::DeviceDescriptor::default());
    let kinds = Kinds::<u32, u32>::default();
    let making = Barrier::new(2);
    let made = AtomicUsize::new(0);
    let answers: Vec<_> = std::thread::scope(|threads| {
        let panics = threads.spawn(|| {
            kinds.held(&device, Some(1), || {
                making.wait();
                // Long enough that the others wait for it rather than make their own.
                std::thread::sleep(std::time::Duration::from_millis(50));
                panic!("the driver failed");
            });
        });
        making.wait();
        let waits: Vec<_> = (0..3)
            .map(|_| {
                threads.spawn(|| {
                    let held = kinds.held(&device, Some(1), || {
                        made.fetch_add(1, Ordering::Relaxed);
                        7
                    });
                    held.pipeline
                })
            })
            .collect();
        assert!(panics.join().is_err());
        waits.into_iter().map(|wait| wait.join().unwrap()).collect()
    });
    assert_eq!(answers, [7, 7, 7]);
    assert!(made.load(Ordering::Relaxed) >= 1);
}
