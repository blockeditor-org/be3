//! The pipelines the apps of one device share: apps drawn by the same renderer ask for the same
//! ones, and making one takes the driver tens of milliseconds. One is made once, by the first to
//! ask, and is let go of with the last that holds it. What it was made of, its shader's source
//! included, stays until the next new pipeline is made.
//!
//! In a browser each app draws on a device of its own worker's, so there is nothing to share.

use std::hash::Hash;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError, Weak};
use std::time::{Duration, Instant};

use crate::tables::HashMap;

/// A shader module, and all of the WGSL it was made of.
#[derive(Clone)]
pub(crate) struct Module {
    pub(super) module: wgpu::ShaderModule,
    pub(super) source: Arc<str>,
}

/// A bind group layout, and what it was made of; none for one a pipeline derived, whose groups
/// may be that pipeline's alone.
pub(crate) struct GroupLayout {
    pub(super) layout: wgpu::BindGroupLayout,
    pub(super) entries: Option<Arc<[wgpu::BindGroupLayoutEntry]>>,
}

#[derive(Clone)]
pub(crate) struct PipelineLayout {
    pub(super) layout: wgpu::PipelineLayout,
    pub(super) key: Option<Arc<LayoutKey>>,
}

/// wgpu takes a bind group of any layout with the same entries, so apps' own groups fit a
/// pipeline one of them made with its own layout.
#[derive(PartialEq, Eq, Hash)]
pub(crate) struct LayoutKey {
    pub(super) groups: Vec<Option<Arc<[wgpu::BindGroupLayoutEntry]>>>,
    pub(super) immediate_size: u32,
}

#[derive(PartialEq, Eq, Hash)]
struct StageKey {
    source: Arc<str>,
    entry_point: Option<String>,
    /// By name, each value's bits.
    constants: Vec<(String, u64)>,
}

impl StageKey {
    fn of(
        module: &Module,
        entry_point: Option<&str>,
        options: &wgpu::PipelineCompilationOptions<'_>,
    ) -> Self {
        let wgpu::PipelineCompilationOptions {
            constants,
            // Every app's is the default.
            zero_initialize_workgroup_memory: _,
        } = options;
        Self {
            source: Arc::clone(&module.source),
            entry_point: entry_point.map(str::to_owned),
            constants: constants
                .iter()
                .map(|(name, value)| ((*name).to_owned(), value.to_bits()))
                .collect(),
        }
    }
}

#[derive(PartialEq, Eq, Hash)]
struct VertexBufferKey {
    array_stride: u64,
    step_mode: wgpu::VertexStepMode,
    attributes: Vec<wgpu::VertexAttribute>,
}

/// All a render pipeline is made of, compared whole. What an app's device may not do is not in
/// it: that is refused before the pipeline is looked up. The label is, since errors name it.
#[derive(PartialEq, Eq, Hash)]
pub(super) struct RenderKey {
    label: Option<String>,
    layout: Arc<LayoutKey>,
    vertex: StageKey,
    buffers: Vec<Option<VertexBufferKey>>,
    primitive: wgpu::PrimitiveState,
    depth_stencil: Option<wgpu::DepthStencilState>,
    multisample: wgpu::MultisampleState,
    fragment: Option<(StageKey, Vec<Option<wgpu::ColorTargetState>>)>,
}

impl RenderKey {
    /// The key of `descriptor`, whose layout and modules are those given; none for a pipeline
    /// that derives its layout, whose bind groups fit it alone.
    pub(super) fn of(
        descriptor: &wgpu::RenderPipelineDescriptor<'_>,
        layout: Option<&PipelineLayout>,
        vertex_module: &Module,
        fragment_module: Option<&Module>,
    ) -> Option<Self> {
        // Named one by one, so that a field wgpu adds is not left out unseen.
        let wgpu::RenderPipelineDescriptor {
            label,
            layout: _,
            vertex:
                wgpu::VertexState {
                    module: _,
                    entry_point,
                    compilation_options,
                    buffers,
                },
            primitive,
            depth_stencil,
            multisample,
            fragment,
            // No app has it.
            multiview_mask: _,
            // It changes how fast one is made, not what.
            cache: _,
        } = descriptor;
        Some(Self {
            label: label.map(str::to_owned),
            layout: Arc::clone(layout?.key.as_ref()?),
            vertex: StageKey::of(vertex_module, *entry_point, compilation_options),
            buffers: buffers
                .iter()
                .map(|buffer| {
                    buffer.as_ref().map(
                        |wgpu::VertexBufferLayout {
                             array_stride,
                             step_mode,
                             attributes,
                         }| VertexBufferKey {
                            array_stride: *array_stride,
                            step_mode: *step_mode,
                            attributes: attributes.to_vec(),
                        },
                    )
                })
                .collect(),
            primitive: *primitive,
            depth_stencil: depth_stencil.clone(),
            multisample: *multisample,
            fragment: match (fragment, fragment_module) {
                (Some(fragment), Some(module)) => {
                    let wgpu::FragmentState {
                        module: _,
                        entry_point,
                        compilation_options,
                        targets,
                    } = fragment;
                    Some((
                        StageKey::of(module, *entry_point, compilation_options),
                        targets.to_vec(),
                    ))
                }
                _ => None,
            },
        })
    }
}

/// All a compute pipeline is made of, as `RenderKey`.
#[derive(PartialEq, Eq, Hash)]
pub(super) struct ComputeKey {
    label: Option<String>,
    layout: Arc<LayoutKey>,
    stage: StageKey,
}

impl ComputeKey {
    pub(super) fn of(
        descriptor: &wgpu::ComputePipelineDescriptor<'_>,
        layout: Option<&PipelineLayout>,
        module: &Module,
    ) -> Option<Self> {
        let wgpu::ComputePipelineDescriptor {
            label,
            layout: _,
            module: _,
            entry_point,
            compilation_options,
            cache: _,
        } = descriptor;
        Some(Self {
            label: label.map(str::to_owned),
            layout: Arc::clone(layout?.key.as_ref()?),
            stage: StageKey::of(module, *entry_point, compilation_options),
        })
    }
}

/// A pipeline as it is made: none if making it raised an error.
type Making<P> = OnceLock<Option<P>>;

/// A pipeline an app holds.
pub(crate) struct AppPipeline<P> {
    pub(crate) pipeline: P,
    /// What keeps it there for others to share.
    _shared: Option<Arc<Making<P>>>,
}

impl<P> AppPipeline<P> {
    fn alone(pipeline: P) -> Self {
        Self {
            pipeline,
            _shared: None,
        }
    }
}

/// The pipelines of one kind that apps hold, by what they are made of.
pub(crate) struct Pool<K, P>(Mutex<HashMap<K, Weak<Making<P>>>>);

impl<K, P> Default for Pool<K, P> {
    fn default() -> Self {
        Self(Mutex::default())
    }
}

impl<K: Hash + Eq, P: Clone> Pool<K, P> {
    #[cfg(test)]
    fn live(&self) -> usize {
        let held = self.0.lock().unwrap();
        held.values()
            .filter(|making| making.strong_count() > 0)
            .count()
    }

    /// The pipeline of `key`: another app's, one it is making, which this waits for, or else
    /// what `make` makes. If making it panics, the next that waits makes it. One that raises an
    /// error is each asker's own, made again so that the error is raised where it was asked for.
    pub(crate) fn get_or_make(
        &self,
        device: &wgpu::Device,
        key: impl FnOnce() -> Option<K>,
        make: impl Fn() -> P,
    ) -> AppPipeline<P> {
        // A browser answers an error scope only later, and shares nothing anyway.
        let shares = cfg!(not(target_arch = "wasm32"));
        let Some(key) = shares.then(key).flatten() else {
            return AppPipeline::alone(make());
        };
        let making = {
            let mut held = self.0.lock().unwrap_or_else(PoisonError::into_inner);
            match held.get(&key).and_then(Weak::upgrade) {
                Some(making) => making,
                None => {
                    held.retain(|_, making| making.strong_count() > 0);
                    let making = Arc::default();
                    held.insert(key, Arc::downgrade(&making));
                    making
                }
            }
        };
        match making.get_or_init(|| without_error(device, &make)) {
            Some(pipeline) => AppPipeline {
                pipeline: pipeline.clone(),
                _shared: Some(making),
            },
            None => AppPipeline::alone(make()),
        }
    }
}

/// What `make` makes, unless it raises an error, which reaches nobody.
pub fn without_error<P>(device: &wgpu::Device, make: impl FnOnce() -> P) -> Option<P> {
    let scopes = [
        wgpu::ErrorFilter::Validation,
        wgpu::ErrorFilter::OutOfMemory,
        wgpu::ErrorFilter::Internal,
    ]
    .map(|filter| device.push_error_scope(filter));
    let made = make();
    let errors = scopes
        .into_iter()
        .rev()
        .filter_map(|scope| crate::caught(scope.pop()))
        .count();
    (errors == 0).then_some(made)
}

/// The pipelines apps that draw on one device share: whoever has the device keeps one of these
/// beside it, and gives it to each app's gpu (`Gpu::sharing_pipelines`).
#[derive(Clone, Default)]
pub struct SharedPipelines(Arc<Shared>);

#[derive(Default)]
struct Shared {
    render: Pool<RenderKey, wgpu::RenderPipeline>,
    compute: Pool<ComputeKey, wgpu::ComputePipeline>,
    /// What the driver keeps of what it compiled, if the host keeps that between starts.
    cache: Option<wgpu::PipelineCache>,
    /// How many were made since the start, and the microseconds that took.
    made: AtomicU32,
    took: AtomicU64,
}

impl SharedPipelines {
    /// Pipelines the driver makes from what `cache` holds, where it holds them, and adds to it.
    pub fn cached_in(cache: wgpu::PipelineCache) -> Self {
        Self(Arc::new(Shared {
            cache: Some(cache),
            ..Shared::default()
        }))
    }

    /// Makes a pipeline with `make`, given the cache to make it from, and counts it (`made`).
    /// Every pipeline of an app's is made through this, and the host's own that show what apps drew.
    pub fn making<P>(&self, make: impl FnOnce(Option<&wgpu::PipelineCache>) -> P) -> P {
        // A browser has no `Instant`, and nothing asks there.
        if cfg!(target_arch = "wasm32") {
            return make(None);
        }
        let started = Instant::now();
        let made = make(self.0.cache.as_ref());
        let took = u64::try_from(started.elapsed().as_micros()).unwrap_or(u64::MAX);
        self.0.took.fetch_add(took, Ordering::Relaxed);
        self.0.made.fetch_add(1, Ordering::Relaxed);
        made
    }

    /// How many were made since the start, and how long making them took, summed over threads.
    pub fn made(&self) -> (u32, Duration) {
        let took = Duration::from_micros(self.0.took.load(Ordering::Relaxed));
        (self.0.made.load(Ordering::Relaxed), took)
    }

    /// How many pipelines apps hold through it.
    #[cfg(test)]
    pub(crate) fn live(&self) -> usize {
        self.0.render.live() + self.0.compute.live()
    }

    pub(super) fn render(&self) -> &Pool<RenderKey, wgpu::RenderPipeline> {
        &self.0.render
    }

    pub(super) fn compute(&self) -> &Pool<ComputeKey, wgpu::ComputePipeline> {
        &self.0.compute
    }
}
