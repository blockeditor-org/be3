use super::web::*;
use super::*;

#[test]
fn a_map_cut_short_settles_failed_once_and_never_settles_a_later_one() {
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
    let map = |gpu: &mut Gpu| gpu.map_async(GpuBuffer(buffer.0), GpuMapMode::READ, None, None);
    let cut_short = map(&mut gpu);
    gpu.gpu_buffer_unmap(GpuBuffer(buffer.0)).unwrap();
    let first: Result<(), MapAsyncError> = settled(&mut gpu, cut_short);
    assert!(
        matches!(
            first.map_err(|error| error.kind),
            Err(MapAsyncErrorKind::AbortError)
        ),
        "a map unmapped before it settled fails"
    );

    let mapping = map(&mut gpu);
    let second: Result<(), MapAsyncError> = settled(&mut gpu, mapping);
    assert!(
        second.is_ok(),
        "the first map's late callback settles nothing of the second"
    );
    assert!(
        gpu.poll(false, Vec::new()).is_empty(),
        "each ticket is answered once"
    );
    gpu.gpu_buffer_unmap(GpuBuffer(buffer.0)).unwrap();

    let landed = map(&mut gpu);
    gpu.settling.poll(&gpu.device, true).unwrap();
    assert_eq!(gpu.settling.map_state(buffer.0), Some(true));
    gpu.gpu_buffer_unmap(GpuBuffer(buffer.0)).unwrap();
    let unheard: Result<(), MapAsyncError> = settled(&mut gpu, landed);
    assert!(
        unheard.is_err(),
        "a map that landed fails too, unmapped before the app heard of it"
    );

    let pending = map(&mut gpu);
    let losing = gpu.lost(device);
    gpu.gpu_device_destroy(device);
    let settled = gpu.poll(true, Vec::new());
    let third: Result<(), MapAsyncError> = answer(&settled, pending);
    assert!(
        third.is_err(),
        "destroying the device fails its pending map"
    );
    let lost: GpuDeviceLostInfo = answer(&settled, losing);
    assert_eq!(
        gpu.gpu_device_lost_info_reason(lost),
        GpuDeviceLostReason::Destroyed
    );
    assert!(gpu.take_logged().is_empty());
}
