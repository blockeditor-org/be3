//! The pipelines the driver compiled, kept on the device so a later start has them back instead of
//! compiling them again. Desktop drivers keep such a cache themselves; Android leaves it to the
//! app.
//!
//! It is an entry beside the V8 code cache's (`cache`), written by the same thread at the same
//! times, whole or not at all, and refused unless it is as it was written: a driver trusts what it
//! is handed past its header, which names its vendor, device and version.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use be_wasm_gpu_host::SharedPipelines;

use crate::cache;

/// The most an entry holds. A session whose pipelines come to more leaves the one before it: it is
/// read and hashed as the host opens its window, 6 ms a megabyte on a CPU without SHA
/// instructions.
const MOST: usize = 4 << 20;

const EXTENSION: &str = "pipelines";

/// The pipelines apps on a host's device were given since the start, for its performance report.
#[derive(Clone, Debug)]
pub struct PipelinesMade {
    pub adapter: String,
    pub driver: String,
    pub made: u32,
    /// How long making them took, summed over threads.
    pub took: Duration,
    /// What of them is kept between starts; none where the driver is left to it.
    pub kept: Option<PipelinesKept>,
}

#[derive(Clone, Debug)]
pub struct PipelinesKept {
    /// The bytes an earlier start left, and how long reading them and handing them to the driver
    /// took.
    pub before: usize,
    pub reading: Duration,
    /// The bytes the driver had when last asked; none if it was not yet.
    pub now: Option<usize>,
}

/// The entry's part of `PipelinesMade`, told by the thread that writes it.
pub(crate) struct Entry {
    before: usize,
    reading: Duration,
    /// 0 until the driver was asked: what it answers has a header at least.
    now: AtomicUsize,
}

/// The pipelines apps on one device share, and where they are kept between starts, if they are.
#[derive(Clone, Default)]
pub(crate) struct Pipelines {
    pub(crate) shared: SharedPipelines,
    pub(crate) entry: Option<Arc<Entry>>,
}

impl Pipelines {
    pub(crate) fn made(&self, device: &wgpu::Device) -> PipelinesMade {
        let adapter = device.adapter_info();
        let (made, took) = self.shared.made();
        PipelinesMade {
            adapter: adapter.name,
            driver: format!("{} {}", adapter.driver, adapter.driver_info),
            made,
            took,
            kept: self.entry.as_ref().map(|entry| PipelinesKept {
                before: entry.before,
                reading: entry.reading,
                now: Some(entry.now.load(Ordering::Relaxed)).filter(|now| *now > 0),
            }),
        }
    }
}

pub(crate) struct KeptPipelines {
    cache: wgpu::PipelineCache,
    pipelines: Pipelines,
    path: PathBuf,
    /// The size of what was found at `path`, or last written there.
    written: usize,
    /// How many pipelines were made as of the last `write`.
    seen: u32,
}

/// The pipelines apps on `device` share: kept between starts on Android, in the directory of the
/// code cache where there is one.
pub(crate) fn on(device: &wgpu::Device) -> Pipelines {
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
        let started = Instant::now();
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
        let before = found.map_or(0, |found| found.len());
        Some(Self {
            pipelines: Pipelines {
                shared: SharedPipelines::cached_in(cache.clone()),
                entry: Some(Arc::new(Entry {
                    before,
                    reading: started.elapsed(),
                    now: AtomicUsize::new(0),
                })),
            },
            cache,
            path,
            written: before,
            seen: 0,
        })
    }

    pub(crate) fn pipelines(&self) -> Pipelines {
        self.pipelines.clone()
    }

    /// Writes what the driver compiled, if it grew since the last write.
    pub(crate) fn write(&mut self) {
        let (made, took) = self.pipelines.shared.made();
        if made == self.seen {
            return;
        }
        self.seen = made;
        let data = self.cache.get_data().unwrap_or_default();
        if let Some(entry) = &self.pipelines.entry {
            entry.now.store(data.len(), Ordering::Relaxed);
        }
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
