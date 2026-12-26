//! The pipelines the driver compiled, kept on the device so a later start has them back instead of
//! compiling them again. Desktop drivers keep such a cache themselves; Android leaves it to the
//! app.
//!
//! It is an entry in a directory of its own beside the V8 code cache's (`cache`), as an update of
//! the host changes few shaders and no driver, written by the same thread at the same times, whole
//! or not at all, and refused unless it is as it was written: a driver trusts what it is handed
//! past its header, which names its vendor, device and version.
//!
//! Whole is not good to the driver yet: one that crashed on what it once gave would do so at every
//! start. So an entry is moved aside before the driver has it, and is back once pipelines were made
//! with it; one a start left aside is dropped by the next, which begins with none.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use be_wasm_gpu_host::SharedPipelines;

use crate::cache;

/// The most an entry holds, as it is read as the host opens its window.
const MOST: usize = 4 << 20;

/// Of an entry a driver was handed, and made no pipelines with yet.
const ASIDE: &str = "aside";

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
    shared: SharedPipelines,
    entry: Arc<Entry>,
    path: PathBuf,
    /// The checksum of what is at `path`, or aside from it.
    written: String,
    /// How many pipelines were made as of the last `write`.
    seen: u32,
    /// `MOST`, but where a test has less.
    pub(crate) most: usize,
}

/// The pipelines apps on `device` share: kept between starts on Android, in the directory of the
/// code cache where there is one.
pub(crate) fn on(device: &wgpu::Device) -> Pipelines {
    cfg!(target_os = "android")
        .then(|| cache::keep_pipelines(|directory| KeptPipelines::on(device, directory)))
        .flatten()
        .unwrap_or_default()
}

impl KeptPipelines {
    /// Those of `device` in `directory`, under its driver; none on a device that has no such
    /// cache. All else in there is removed: another driver's, and what a start left half written.
    pub(crate) fn on(device: &wgpu::Device, directory: &Path) -> Option<Self> {
        if !device.features().contains(wgpu::Features::PIPELINE_CACHE) {
            return None;
        }
        let adapter = device.adapter_info();
        let name = be_wasm_dylink::identity(
            format!(
                "{} {} {} {} {}",
                adapter.vendor, adapter.device, adapter.name, adapter.driver, adapter.driver_info,
            )
            .as_bytes(),
        );
        let path = directory.join(name);
        for entry in std::fs::read_dir(directory).into_iter().flatten().flatten() {
            if entry.path() != path {
                let _ = std::fs::remove_file(entry.path());
            }
        }
        let started = Instant::now();
        let found = cache::read(&path)
            .filter(|_| std::fs::rename(&path, path.with_extension(ASIDE)).is_ok());
        let kept = found
            .as_deref()
            .and_then(|found| Some((opened(device, Some(found))?, found)));
        let (cache, before) = match kept {
            Some(kept) => kept,
            None => (opened(device, None)?, &[][..]),
        };
        Some(Self {
            shared: SharedPipelines::cached_in(cache.clone()),
            cache,
            entry: Arc::new(Entry {
                before: before.len(),
                reading: started.elapsed(),
                now: AtomicUsize::new(0),
            }),
            path,
            written: cache::checksum(before),
            seen: 0,
            most: MOST,
        })
    }

    pub(crate) fn pipelines(&self) -> Pipelines {
        Pipelines {
            shared: self.shared.clone(),
            entry: Some(Arc::clone(&self.entry)),
        }
    }

    /// Writes what the driver has compiled, if that changed since the last write, or puts back
    /// the entry it was handed. Of more than `most` nothing is written: where an earlier start's
    /// are among them, of builds that may be gone, the entry is dropped and the next start begins
    /// with none; else the last that fit stay.
    pub(crate) fn write(&mut self) {
        let (made, took) = self.shared.made();
        if made == self.seen {
            return;
        }
        self.seen = made;
        let data = self.cache.get_data().unwrap_or_default();
        self.entry.now.store(data.len(), Ordering::Relaxed);
        eprintln!(
            "be-wasm-host: made {made} pipelines in {} ms, with {} bytes of them kept before and \
             {} now",
            took.as_millis(),
            self.entry.before,
            data.len(),
        );
        let aside = self.path.with_extension(ASIDE);
        // By what it holds and not its size: another driver's version may give as many bytes.
        let checksum = cache::checksum(&data);
        let changed = checksum != self.written && !data.is_empty();
        if data.len() > self.most {
            let _ = std::fs::remove_file(aside);
            if self.entry.before > 0 {
                let _ = std::fs::remove_file(&self.path);
            }
        } else if changed && cache::write(&self.path, &data).is_ok() {
            self.written = checksum;
            let _ = std::fs::remove_file(aside);
        } else {
            let _ = std::fs::rename(aside, &self.path);
        }
    }
}

/// `device`'s cache with `data` in it; none if the driver refuses it, whose error reaches nobody.
fn opened(device: &wgpu::Device, data: Option<&[u8]>) -> Option<wgpu::PipelineCache> {
    be_wasm_gpu_host::without_error(device, || {
        // The data is what this device's driver gave, as its hash and name say.
        // unsafe(ffi)
        unsafe {
            device.create_pipeline_cache(&wgpu::PipelineCacheDescriptor {
                label: Some("kept pipelines"),
                data,
                fallback: true,
            })
        }
    })
}
