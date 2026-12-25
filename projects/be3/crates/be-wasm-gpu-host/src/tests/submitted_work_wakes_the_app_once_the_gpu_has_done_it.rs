use super::web::*;
use super::*;

#[test]
fn submitted_work_wakes_the_app_once_the_gpu_has_done_it() {
    let (mut gpu, wakes) = waking();
    let device = device(&mut gpu, Vec::new()).unwrap();
    let queue = gpu.gpu_device_queue(device);
    gpu.gpu_queue_submit(queue, vec![]);
    forget_wakes(&wakes);
    let working = gpu.on_submitted_work_done(queue);
    wakes
        .recv_timeout(std::time::Duration::from_secs(30))
        .expect("the done work woke the app");
    let () = web::settled_now(&mut gpu, working);
    assert!(
        gpu.poll(false, Vec::new()).is_empty(),
        "each ticket is answered once"
    );
}
