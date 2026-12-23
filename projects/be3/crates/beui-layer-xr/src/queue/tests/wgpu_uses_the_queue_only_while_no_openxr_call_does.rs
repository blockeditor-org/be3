use std::sync::mpsc;

use super::*;
use crate::{Link, tests::Monado};

#[test]
fn wgpu_uses_the_queue_only_while_no_openxr_call_does() {
    let (_held, directory) = Monado::directory("queue");
    let monado = Monado::start(&directory);
    let link = Link::new("beui-layer-xr test");
    let gpu = pollster::block_on(beui_renderer_wgpu::present::create_offscreen(
        beui_renderer_wgpu::offscreen::FORMAT,
        link.open_device(&[]),
    ))
    .expect("OpenXR's Vulkan device opens")
    .setup();

    // What wgpu submits, waits for the queue and presents with are the functions that take the
    // lock.
    {
        // unsafe(ffi)
        let device = unsafe { gpu.device.as_hal::<wgpu::hal::api::Vulkan>() }.expect("Vulkan");
        let device = device.raw_device();
        let functions = device.fp_v1_0();
        assert_eq!(
            functions.queue_submit as usize,
            submit as *const () as usize
        );
        assert_eq!(
            functions.queue_wait_idle as usize,
            queue_idle as *const () as usize
        );
        assert_eq!(
            functions.device_wait_idle as usize,
            device_idle as *const () as usize
        );
        assert_eq!(
            device.fp_v1_3().queue_submit2 as usize,
            submit2 as *const () as usize
        );
    }
    // As anything else of a device's that wgpu looks up, how it presents.
    let presents = locked(0, b"vkQueuePresentKHR", std::ptr::null());
    assert_eq!(presents, Some(present as *const c_void));

    // Each device keeps its own: a queue of this one's finds them by what it shares with it.
    {
        // unsafe(ffi)
        let hal = unsafe { gpu.device.as_hal::<wgpu::hal::api::Vulkan>() }.expect("Vulkan");
        let (device, queue) = (hal.raw_device().handle(), hal.raw_queue());
        assert_eq!(dispatch(queue), dispatch(device));
        let submits = SUBMIT.read().expect("no thread panicked with it");
        assert!(submits.contains_key(&dispatch(device)));
    }

    // A submit made while a call of the runtime's has the queue ends after it.
    let (order, happened) = mpsc::channel();
    let submitted = order.clone();
    std::thread::scope(|threads| {
        alone(|| {
            threads.spawn(|| {
                gpu.queue.submit([]);
                submitted.send("submitted").expect("the test hears it");
            });
            assert!(QUEUE.try_lock().is_err(), "the queue is held");
            order.send("ran").expect("the test hears it");
        });
    });
    assert_eq!(
        happened.try_iter().collect::<Vec<_>>(),
        ["ran", "submitted"]
    );
    drop((link, gpu, monado));
    crate::tests::remove(&directory);
}
