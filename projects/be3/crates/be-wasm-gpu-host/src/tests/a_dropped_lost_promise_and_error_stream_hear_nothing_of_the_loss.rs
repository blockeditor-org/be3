use super::web::*;
use super::*;

#[test]
fn a_dropped_lost_promise_and_error_stream_hear_nothing_of_the_loss() {
    let mut gpu = gpu();
    let device = device(&mut gpu, Vec::new()).unwrap();
    let dropped_lost = gpu.lost(device);
    let dropped_errors = gpu.on_uncaptured_error(device);
    let lost = gpu.lost(device);
    let settled =
        gpu.poll(false, &[dropped_lost, dropped_errors]);
    assert!(settled.is_empty(), "nothing is lost yet: {settled:?}");
    gpu.gpu_device_destroy(device);
    let settled =
        gpu.poll(true, &[]);
    let tickets: Vec<u32> = settled.iter().map(|settled| settled.ticket).collect();
    assert_eq!(
        tickets,
        vec![lost],
        "only the lost promise still held hears the loss; the dropped stream gets no end"
    );
}
