use std::panic::{AssertUnwindSafe, catch_unwind};

use crate::webgpu::Pool;

#[test]
fn a_pipeline_whose_maker_panics_is_made_by_the_next_to_ask() {
    let (device, _queue) = wgpu::Device::noop(&wgpu::DeviceDescriptor::default());
    let pool = Pool::<u32, u32>::default();
    let panicked = catch_unwind(AssertUnwindSafe(|| {
        pool.get_or_make(&device, || Some(2), || panic!("the driver failed"))
    }));
    assert!(panicked.is_err());
    let made = std::cell::Cell::new(0);
    let make = || {
        made.set(made.get() + 1);
        8
    };
    let next = pool.get_or_make(&device, || Some(2), make);
    let another = pool.get_or_make(&device, || Some(2), make);
    assert_eq!((next.pipeline, another.pipeline), (8, 8));
    assert_eq!(
        made.get(),
        1,
        "the next to ask makes it, for the others too"
    );
}
