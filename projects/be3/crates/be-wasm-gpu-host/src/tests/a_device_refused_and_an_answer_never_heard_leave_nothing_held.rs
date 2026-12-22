use super::web::*;
use super::*;

/// What only an answer names, the app has no handle to drop: the host lets go of it with the ticket.
#[test]
fn a_device_refused_and_an_answer_never_heard_leave_nothing_held() {
    let mut gpu = gpu();
    let device = device(&mut gpu, Vec::new()).unwrap();
    let held = gpu.objects_held();

    // The noop device has no such feature, so its limits are never read.
    let record = gpu.record_option_gpu_size64_new();
    gpu.record_option_gpu_size64_add(
        RecordOptionGpuSize64(record.0),
        "maxBindGroups".into(),
        Some(4),
    );
    let descriptor = GpuDeviceDescriptor {
        required_features: Some(vec![GpuFeatureName::Subgroups]),
        required_limits: Some(record),
        default_queue: None,
        label: None,
    };
    let refused = gpu.new_device(Some(descriptor));
    assert!(refused.is_err(), "{refused:?}");
    assert_eq!(
        gpu.objects_held(),
        held,
        "the limits asked for are let go of"
    );

    let instance = gpu.get_gpu();
    let adapter = gpu.request_adapter(instance, None);
    let made = gpu.request_device(GpuAdapter(0), None);
    gpu.gpu_device_push_error_scope(device, GpuErrorFilter::Validation);
    gpu.gpu_device_create_buffer(
        device,
        buffer(GpuBufferUsage::MAP_READ | GpuBufferUsage::MAP_WRITE),
    );
    let popped = gpu.pop_error_scope(device);
    assert_ne!(gpu.objects_held(), held);
    gpu.poll(false, vec![adapter, made, popped]);
    let mut left = gpu.objects_held();
    // The invalid buffer the app holds has a label of its own.
    left[5] = held[5];
    assert_eq!(left, held, "what the answers named is let go of");
}
