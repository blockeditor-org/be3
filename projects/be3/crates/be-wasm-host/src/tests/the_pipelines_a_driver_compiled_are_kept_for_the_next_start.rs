use super::kept_on_lavapipe::*;
use crate::kept_pipelines::KeptPipelines;

#[test]
fn the_pipelines_a_driver_compiled_are_kept_for_the_next_start() {
    let directory = directory("kept-pipelines");
    std::fs::write(directory.join("another-driver"), "stale").unwrap();
    std::fs::write(directory.join("killed.7.part"), "half").unwrap();
    let device = lavapipe(wgpu::Features::PIPELINE_CACHE);
    assert_eq!(started(&device, &directory), 0, "none is kept yet");
    let kept = entries(&directory);
    assert_eq!(kept.len(), 1, "what else was there is gone: {kept:?}");
    let size = std::fs::metadata(&kept[0]).unwrap().len();
    let found = started(&device, &directory);
    assert!(found > 0 && (found as u64) < size, "the next start has it");

    let mut damaged = std::fs::read(&kept[0]).unwrap();
    *damaged.last_mut().unwrap() ^= 1;
    std::fs::write(&kept[0], damaged).unwrap();
    assert_eq!(started(&device, &directory), 0, "a damaged one is not used");
    assert_eq!(started(&device, &directory), found, "and is written again");

    let (plain, _) = lavapipe(wgpu::Features::empty());
    assert!(
        KeptPipelines::on(&plain, &directory).is_none(),
        "a device without such a cache keeps none"
    );
}
