//! The pipelines the driver compiled, kept on the device so a later start has them back instead of
//! compiling them again. Desktop drivers keep such a cache themselves; Android leaves it to the
//! app.
//!
//! It is an entry beside the V8 code cache's (`cache`), written by the same thread at the same
//! times, whole or not at all, and refused unless it is as it was written: a driver trusts what it
//! is handed past its header, which names its vendor, device and version.

use std::path::{Path, PathBuf};

use be_wasm_gpu_host::SharedPipelines;

use crate::cache;

/// The most an entry holds. A session whose pipelines come to more leaves the one before it.
const MOST: usize = 16 << 20;

const EXTENSION: &str = "pipelines";

pub(crate) struct KeptPipelines {
    cache: wgpu::PipelineCache,
    pipelines: SharedPipelines,
    path: PathBuf,
    /// The size of what was found at `path`, or last written there.
    written: usize,
    /// How many pipelines were made as of the last `write`.
    seen: u32,
}

/// The pipelines apps on `device` share: kept between starts on Android, in the directory of the
/// code cache where there is one.
pub(crate) fn on(device: &wgpu::Device) -> SharedPipelines {
    cfg!(target_os = "android")
        .then(|| {
            cache::keep_pipelines(|directory, build| KeptPipelines::on(device, directory, build))
        })
        .flatten()
        .unwrap_or_default()
}

impl KeptPipelines {
    /// Those of `device` in `directory`, under `build` and the driver; none on a device that
    /// has no such cache. What another build or driver left there is removed.
    pub(crate) fn on(device: &wgpu::Device, directory: &Path, build: &str) -> Option<Self> {
        if !device.features().contains(wgpu::Features::PIPELINE_CACHE) {
            return None;
        }
        let adapter = device.adapter_info();
        let name = be_wasm_dylink::identity(
            format!(
                "{build} {} {} {} {} {}",
                adapter.vendor, adapter.device, adapter.name, adapter.driver, adapter.driver_info,
            )
            .as_bytes(),
        );
        let path = directory.join(name).with_extension(EXTENSION);
        for entry in std::fs::read_dir(directory).into_iter().flatten().flatten() {
            let other = entry.path();
            if other != path && other.extension().is_some_and(|kind| kind == EXTENSION) {
                let _ = std::fs::remove_file(other);
            }
        }
        let found = cache::read(&path);
        // The data is what this device's driver gave, as its hash and name say.
        // unsafe(ffi)
        let cache = unsafe {
            device.create_pipeline_cache(&wgpu::PipelineCacheDescriptor {
                label: Some("kept pipelines"),
                data: found.as_deref(),
                fallback: true,
            })
        };
        Some(Self {
            pipelines: SharedPipelines::cached_in(cache.clone()),
            cache,
            path,
            written: found.map_or(0, |found| found.len()),
            seen: 0,
        })
    }

    pub(crate) fn pipelines(&self) -> SharedPipelines {
        self.pipelines.clone()
    }

    #[cfg(test)]
    pub(crate) fn written(&self) -> usize {
        self.written
    }

    /// Writes what the driver compiled, if it grew since the last write.
    pub(crate) fn write(&mut self) {
        let (made, took) = self.pipelines.made();
        if made == self.seen {
            return;
        }
        self.seen = made;
        let data = self.cache.get_data().unwrap_or_default();
        eprintln!(
            "be-wasm-host: made {made} pipelines in {} ms, with {} bytes of them kept before and \
             {} now",
            took.as_millis(),
            self.written,
            data.len(),
        );
        if data.len() > self.written
            && data.len() <= MOST
            && cache::write(&self.path, &data).is_ok()
        {
            self.written = data.len();
        }
    }
}
