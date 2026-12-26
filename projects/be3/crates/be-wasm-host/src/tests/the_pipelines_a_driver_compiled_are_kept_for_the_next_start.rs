use super::*;
use crate::display::Drawn;
use crate::kept_pipelines::KeptPipelines;

/// lavapipe, with a cache of its pipelines or without.
fn lavapipe(features: wgpu::Features) -> (wgpu::Device, wgpu::Queue) {
    let instance = wgpu::Instance::default();
    let adapter = pollster::block_on(instance.request_adapter(&Default::default()))
        .expect("the test has lavapipe");
    pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        required_features: features,
        ..Default::default()
    }))
    .expect("lavapipe gives a device")
}

fn entries(directory: &std::path::Path) -> Vec<std::path::PathBuf> {
    std::fs::read_dir(directory)
        .into_iter()
        .flatten()
        .map(|entry| entry.unwrap().path())
        .collect()
}

/// A start: what `directory` kept, after an app on `device` made its pipeline and the cache was
/// written.
fn started((device, queue): &(wgpu::Device, wgpu::Queue), directory: &std::path::Path) -> usize {
    let mut kept =
        KeptPipelines::on(device, directory, "build").expect("lavapipe has a pipeline cache");
    let drawn = Drawn {
        device: device.clone(),
        queue: queue.clone(),
        pipelines: kept.pipelines(),
    };
    let host = Host::with(Devices::Given(drawn), Flavor::App).unwrap();
    let mut app = host.load_bytes(WEBGPU).unwrap();
    app.start().unwrap();
    app.step().unwrap();
    let told = |kept: &KeptPipelines| kept.pipelines().made(device);
    assert_eq!(told(&kept).made, 1, "the app makes one");
    assert_eq!(told(&kept).kept.unwrap().now, None);
    kept.write();
    let told = told(&kept).kept.unwrap();
    assert!(told.now.is_some(), "the driver was asked what it has");
    told.before
}

#[test]
fn the_pipelines_a_driver_compiled_are_kept_for_the_next_start() {
    let directory = std::env::temp_dir().join(format!("kept-pipelines-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    std::fs::write(directory.join("another-build.pipelines"), "stale").unwrap();
    let device = lavapipe(wgpu::Features::PIPELINE_CACHE);
    assert_eq!(started(&device, &directory), 0, "none is kept yet");
    let kept = entries(&directory);
    assert_eq!(kept.len(), 1, "another build's is gone: {kept:?}");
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
        KeptPipelines::on(&plain, &directory, "build").is_none(),
        "a device without such a cache keeps none"
    );
}
