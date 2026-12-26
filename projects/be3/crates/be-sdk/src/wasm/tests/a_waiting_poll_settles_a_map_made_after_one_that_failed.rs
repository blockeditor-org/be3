use super::*;

/// The host's waiting poll returns at the first thing that settles; a map that failed before
/// (its buffer unmapped while it was pending) must not answer a later map's waiting poll in its
/// place. Repeated, as it raced.
#[test]
fn a_waiting_poll_settles_a_map_made_after_one_that_failed() {
    let (device, _queue) = gpu();
    for _ in 0..100 {
        let buffer = readable(&device, 8);
        let failed = map(&buffer, wgpu::MapMode::Read);
        buffer.unmap();
        assert_eq!(*failed.lock().unwrap(), Some(Err(wgpu::BufferAsyncError)));
        let answer = map(&buffer, wgpu::MapMode::Read);
        device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        assert_eq!(
            *answer.lock().unwrap(),
            Some(Ok(())),
            "a waiting poll settles every map pending"
        );
        buffer.unmap();
    }
}
