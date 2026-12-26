use super::kept_on_lavapipe::*;

#[test]
fn an_entry_a_start_died_with_is_not_handed_to_the_driver_again() {
    let directory = directory("pipelines-aside");
    let device = lavapipe(wgpu::Features::PIPELINE_CACHE);
    assert_eq!(started(&device, &directory), 0);
    let kept = begun(&device, &directory);
    assert!(kept.pipelines().made(&device.0).kept.unwrap().before > 0);
    // It died here, or while it made its first pipelines.
    drop(kept);
    assert_eq!(started(&device, &directory), 0, "the next begins with none");
    assert!(started(&device, &directory) > 0, "and keeps its own");
    assert_eq!(entries(&directory).len(), 1, "nothing is left aside");
}
