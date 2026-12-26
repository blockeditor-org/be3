//! What the tests of the pipelines a driver keeps share.

use super::*;
use crate::display::Drawn;
use crate::kept_pipelines::KeptPipelines;

/// lavapipe, with a cache of its pipelines or without.
pub(super) fn lavapipe(features: wgpu::Features) -> (wgpu::Device, wgpu::Queue) {
    let instance = wgpu::Instance::default();
    let adapter = pollster::block_on(instance.request_adapter(&Default::default()))
        .expect("the test has lavapipe");
    pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        required_features: features,
        ..Default::default()
    }))
    .expect("lavapipe gives a device")
}

pub(super) fn entries(directory: &std::path::Path) -> Vec<std::path::PathBuf> {
    std::fs::read_dir(directory)
        .into_iter()
        .flatten()
        .map(|entry| entry.unwrap().path())
        .collect()
}

/// An app on `device` makes its pipeline with what `kept` has of it.
pub(super) fn makes((device, queue): &(wgpu::Device, wgpu::Queue), kept: &KeptPipelines) {
    let drawn = Drawn {
        device: device.clone(),
        queue: queue.clone(),
        pipelines: kept.pipelines(),
    };
    let host = Host::with(Devices::Given(drawn), Flavor::App).unwrap();
    let mut app = host.load_bytes(WEBGPU).unwrap();
    app.start().unwrap();
    app.step().unwrap();
}

/// A start that ran until its pipelines were written: the bytes it was given of an earlier's.
pub(super) fn started(on: &(wgpu::Device, wgpu::Queue), directory: &std::path::Path) -> usize {
    let mut kept = begun(on, directory);
    makes(on, &kept);
    let told = |kept: &KeptPipelines| kept.pipelines().made(&on.0);
    assert_eq!(told(&kept).made, 1, "the app makes one");
    assert_eq!(told(&kept).kept.unwrap().now, None);
    kept.write();
    let told = told(&kept).kept.unwrap();
    assert!(told.now.is_some(), "the driver was asked what it has");
    told.before
}

pub(super) fn begun(
    (device, _): &(wgpu::Device, wgpu::Queue),
    directory: &std::path::Path,
) -> KeptPipelines {
    KeptPipelines::on(device, directory, "build").expect("lavapipe has a pipeline cache")
}

pub(super) fn directory(name: &str) -> std::path::PathBuf {
    let directory = std::env::temp_dir().join(format!("{name}-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    directory
}
