use super::web::*;
use super::*;

/// Polls until each of `tickets` has settled, and answers whether each map succeeded.
fn maps(gpu: &mut Gpu, tickets: &[u32]) -> Vec<bool> {
    let mut answers: Vec<Option<bool>> = vec![None; tickets.len()];
    for _ in 0..16 {
        for settled in gpu.settle(true, &[]) {
            if let Some(at) = tickets.iter().position(|ticket| *ticket == settled.ticket) {
                let value = settled.value.expect("a map settles with a value");
                let answer: Result<(), MapAsyncError> =
                    be_wasm_ops::decode(&value).expect("what settled decodes");
                answers[at] = Some(answer.is_ok());
            }
        }
        if answers.iter().all(Option::is_some) {
            break;
        }
    }
    answers
        .into_iter()
        .zip(tickets)
        .map(|(answer, ticket)| answer.unwrap_or_else(|| panic!("ticket {ticket} did not settle")))
        .collect()
}

/// wgpu maps a buffer in a poll without holding its state, so an unmap that meets the background
/// poller there is lost and leaves the buffer mapped. A buffer the app unmaps while its map is
/// pending is unmapped on the device only once that map lands: a map asked for meanwhile waits
/// for it and then maps, one unmapped meanwhile fails, and destroying the buffer fails one still
/// waiting.
///
/// Until it lands the device's buffer keeps its map: wgpu refuses another at once.
#[test]
fn a_buffer_unmapped_while_mapping_maps_again_once_that_map_lands() {
    let mut gpu = gpu();
    let device = device(&mut gpu, Vec::new()).unwrap();
    let buffer = gpu.gpu_device_create_buffer(
        device,
        GpuBufferDescriptor {
            size: 8,
            usage: GpuBufferUsage::MAP_READ | GpuBufferUsage::COPY_DST,
            mapped_at_creation: None,
            label: None,
        },
    );
    let map = |gpu: &mut Gpu, ticket| {
        gpu.gpu_buffer_map_async(
            GpuBuffer(buffer.0),
            GpuMapMode::READ,
            None,
            None,
            be_wasm_ops::local::Promise::new(ticket),
        )
    };
    let state = |gpu: &mut Gpu| gpu.gpu_buffer_map_state(GpuBuffer(buffer.0));

    map(&mut gpu, 1);
    gpu.gpu_buffer_unmap(GpuBuffer(buffer.0)).unwrap();
    assert_eq!(state(&mut gpu), GpuBufferMapState::Unmapped);
    // The device's buffer still has that map in flight, so it is not unmapped under it: wgpu
    // refuses a second map of it at once, which it would take had the app's unmap reached it.
    let probed = Arc::new(Mutex::new(None));
    let answered = Arc::clone(&probed);
    gpu.buffers
        .get(buffer.0, "buffer")
        .expect("the buffer is held")
        .map_async(wgpu::MapMode::Read, .., move |result| {
            *answered.lock().unwrap() = Some(result.is_ok());
        });
    assert_eq!(
        *probed.lock().unwrap(),
        Some(false),
        "the app's unmap waits for the map in flight instead of reaching the device"
    );
    map(&mut gpu, 2);
    assert_eq!(state(&mut gpu), GpuBufferMapState::Pending);
    assert_eq!(
        maps(&mut gpu, &[1, 2]),
        [false, true],
        "the unmapped map fails and the one asked for after it maps"
    );
    assert_eq!(state(&mut gpu), GpuBufferMapState::Mapped);
    gpu.gpu_buffer_unmap(GpuBuffer(buffer.0)).unwrap();

    map(&mut gpu, 3);
    gpu.gpu_buffer_unmap(GpuBuffer(buffer.0)).unwrap();
    map(&mut gpu, 4);
    gpu.gpu_buffer_unmap(GpuBuffer(buffer.0)).unwrap();
    map(&mut gpu, 5);
    assert_eq!(
        maps(&mut gpu, &[3, 4, 5]),
        [false, false, true],
        "a waiting map unmapped in turn fails, and the last maps"
    );
    gpu.gpu_buffer_unmap(GpuBuffer(buffer.0)).unwrap();

    map(&mut gpu, 6);
    gpu.gpu_buffer_unmap(GpuBuffer(buffer.0)).unwrap();
    map(&mut gpu, 7);
    gpu.gpu_buffer_destroy(GpuBuffer(buffer.0));
    assert_eq!(
        maps(&mut gpu, &[6, 7]),
        [false, false],
        "destroying the buffer fails the map waiting on it"
    );
    assert!(gpu.take_logged().is_empty());
}
