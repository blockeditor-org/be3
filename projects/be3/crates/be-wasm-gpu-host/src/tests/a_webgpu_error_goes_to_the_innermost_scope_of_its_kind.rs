use super::web::*;
use super::*;

#[test]
fn a_webgpu_error_goes_to_the_innermost_scope_of_its_kind() {
    let mut gpu = gpu();
    let device = device(&mut gpu, Vec::new()).expect("a device with no features is given");
    gpu.gpu_device_push_error_scope(device, GpuErrorFilter::Validation);
    gpu.gpu_device_push_error_scope(device, GpuErrorFilter::OutOfMemory);
    // A buffer mapped for both reading and writing is a validation error.
    gpu.gpu_device_create_buffer(
        device,
        buffer(GpuBufferUsage::MAP_READ | GpuBufferUsage::MAP_WRITE),
    );
    assert!(
        matches!(pop(&mut gpu, device), Ok(None)),
        "an out-of-memory scope does not catch it"
    );
    let caught = pop(&mut gpu, device)
        .expect("a scope was open")
        .expect("the validation scope caught the error");
    assert!(matches!(
        gpu.gpu_error_kind(caught),
        GpuErrorKind::ValidationError
    ));
    assert!(!gpu.gpu_error_message(caught).is_empty());
    assert!(
        matches!(
            pop(&mut gpu, device).map_err(|error| error.kind),
            Err(PopErrorScopeErrorKind::OperationError)
        ),
        "a pop with no scope open is refused"
    );
    assert!(gpu.take_logged().is_empty());
    assert_eq!(
        gpu.take_error(),
        None,
        "an app's error is not a fault of the guest"
    );
}
