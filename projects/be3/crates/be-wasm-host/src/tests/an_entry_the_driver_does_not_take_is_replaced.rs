use super::kept_on_lavapipe::*;

#[test]
fn an_entry_the_driver_does_not_take_is_replaced() {
    let directory = directory("pipelines-refused");
    let device = lavapipe(wgpu::Features::PIPELINE_CACHE);
    started(&device, &directory);
    let path = entries(&directory).remove(0);
    let good = crate::cache::read(&path).unwrap();
    // Whole by its hash, of a driver whose header is another's: longer, and as long.
    for size in [good.len() + 100, good.len()] {
        crate::cache::write(&path, &vec![7; size]).unwrap();
        assert_eq!(
            started(&device, &directory),
            size,
            "it is whole, so it is handed over"
        );
        assert_eq!(
            crate::cache::read(&path).as_ref(),
            Some(&good),
            "the driver's own is there"
        );
    }
}
